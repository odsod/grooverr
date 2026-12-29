//! `ProjectionService`: the folders that games read. The long work, to make the folder as it is asked for, is in [`build`].

pub mod build;
mod folder;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreateProjectionRequest, DeleteProjectionRequest, GetProjectionRequest,
    GetProjectionStatsRequest, ListProjectionsRequest, ListProjectionsResponse, Projection,
    ProjectionService, ProjectionStats, RefreshProjectionRequest, UpdateProjectionRequest,
    projection::State, projection_stats::Level,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        filter, mask,
        page::{self, Page},
        row, time,
    },
    song,
};

const SELECT: &str = "SELECT *, (SELECT count(*) FROM projection_song WHERE projection = projection.path) AS song_count
    FROM projection";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl ProjectionService for App {
    async fn get_projection(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetProjectionRequest>,
    ) -> ServiceResult<Projection> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_projections(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListProjectionsRequest>,
    ) -> ServiceResult<ListProjectionsResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        Response::ok(self.db.read(move |conn| list(conn, &page)).await?)
    }

    async fn get_projection_stats(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetProjectionStatsRequest>,
    ) -> ServiceResult<ProjectionStats> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| stats(conn, path)).await?)
    }

    async fn create_projection(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateProjectionRequest>,
    ) -> ServiceResult<Projection> {
        let request = request.to_owned_message();
        let path = format!("projections/{}", request.id.expect("required"));
        let projection = request.projection.into_option().expect("required");
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            insert(tx, changes, &path, &projection)
        });
        let created = created.await?;
        self.signals.projections.wake();
        Response::ok(created)
    }

    async fn update_projection(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateProjectionRequest>,
    ) -> ServiceResult<Projection> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let projection = request.projection.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &projection);
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            update(tx, changes, &path, &projection, &fields)
        });
        let updated = updated.await?;
        self.signals.projections.wake();
        Response::ok(updated)
    }

    async fn refresh_projection(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RefreshProjectionRequest>,
    ) -> ServiceResult<Projection> {
        let path = request.to_owned_message().path.expect("required");
        let asked = self.db.write(Caller::of(&ctx), move |tx, _| {
            start_again(tx, &path)?;
            get(tx, &path)
        });
        let projection = asked.await?;
        self.signals.projections.wake();
        Response::ok(projection)
    }

    async fn delete_projection(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteProjectionRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        // The worker looks again before it removes a song. This is only to tell the client now.
        build::check_originals(self, &path).await?;
        let deleted = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let projection = get(tx, &path)?;
            let sql = "UPDATE projection SET must_delete = 1 WHERE path = ? AND NOT must_delete";
            if tx.execute(sql, [&path])? > 0 {
                changes.delete(&path, name(&projection));
            }
            start_again(tx, &path)
        });
        deleted.await?;
        self.signals.projections.wake();
        Response::ok(Empty::default())
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Projection> {
    Ok(Projection {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        state: row::value(row, "state")?,
        problems: row::problems(row)?,
        filter: row.get("filter")?,
        sync: row::value(row, "sync")?,
        song_count: row.get("song_count")?,
        pending_song_count: row.get("pending_song_count")?,
        ..Projection::default()
    })
}

/// Reads one projection.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Projection, Error> {
    let projection = conn
        .query_row(&format!("{SELECT} WHERE path = ?"), [path], from_row)
        .optional()?;
    projection.ok_or_else(|| error::not_found(path))
}

fn list(conn: &Connection, page: &Page) -> Result<ListProjectionsResponse, Error> {
    let total = conn.query_row("SELECT count(*) FROM projection", [], |row| row.get(0))?;
    // Without a name, the ID is the name.
    let sql = format!(
        "{SELECT} ORDER BY ifnull(display_name, replace(path, 'projections/', '')) COLLATE NOCASE, path LIMIT ? OFFSET ?"
    );
    let mut projections = conn.prepare(&sql)?;
    let projections = projections.query_map([page.size, page.offset], from_row)?;
    Ok(ListProjectionsResponse {
        results: projections.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListProjectionsResponse::default()
    })
}

/// What is in the folder now. A copy of a song is a song of its own there.
fn stats(conn: &Connection, path: String) -> Result<ProjectionStats, Error> {
    const SONGS: &str = "FROM projection_song built
        JOIN song ON song.pack_folder = built.pack_folder AND song.folder_name = built.song_folder";
    let projection = path.strip_suffix("/stats").unwrap_or(&path);
    get(conn, projection)?;
    let sql = format!(
        "SELECT chart.steps_type, steps.level, count(DISTINCT song.id) AS song_count {SONGS}
            JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart
        WHERE built.projection = ? GROUP BY 1, 2 ORDER BY 2, 1"
    );
    let mut levels = conn.prepare(&sql)?;
    let levels = levels.query_map([projection], |row| {
        Ok(Level {
            steps_type: row::value(row, "steps_type")?,
            level: row.get("level")?,
            song_count: row.get("song_count")?,
            ..Level::default()
        })
    })?;
    let levels = levels.collect::<Result<_, _>>()?;
    let sql = format!(
        "SELECT count(DISTINCT built.pack_folder), ifnull(sum(song.length_seconds), 0) {SONGS} WHERE built.projection = ?"
    );
    let (packs, length) =
        conn.query_row(&sql, [projection], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(ProjectionStats {
        levels,
        pack_count: Some(page::total_size(packs)),
        length_seconds: Some(page::total_size(length)),
        path: Some(path),
        ..ProjectionStats::default()
    })
}

fn insert(
    conn: &Connection,
    changes: &mut Changes,
    path: &str,
    projection: &Projection,
) -> Result<Projection, Error> {
    let filter = check_filter(conn, projection)?;
    let sql =
        "INSERT INTO projection (path, display_name, filter, sync, state, create_time, update_time)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) ON CONFLICT DO NOTHING";
    let inserted = conn.execute(
        sql,
        params![
            path,
            projection.display_name,
            filter,
            sync(projection),
            row::name(State::CREATING),
            time::now(),
        ],
    )?;
    if inserted == 0 {
        return Err(error::already_exists(path));
    }
    let created = get(conn, path)?;
    changes.create(path, name(&created));
    Ok(created)
}

fn update(
    conn: &Connection,
    changes: &mut Changes,
    path: &str,
    projection: &Projection,
    fields: &[String],
) -> Result<Projection, Error> {
    let old = get(conn, path)?;
    let sql = "SELECT must_delete FROM projection WHERE path = ?";
    if conn.query_row(sql, [path], |row| row.get(0))? {
        let why = "It is being deleted, so it cannot be changed. Wait until it is gone, and make a new one.";
        return Err(error::invalid_field("path", why));
    }
    let mut updated = Vec::new();
    for field in fields {
        let value = match field.as_str() {
            "display_name" => projection.display_name.clone(),
            "filter" => Some(check_filter(conn, projection)?),
            "sync" => sync(projection).map(ToOwned::to_owned),
            // The schema refuses all others.
            _ => continue,
        };
        // The names are ours, from the arms above.
        let sql =
            format!("UPDATE projection SET {field} = ?1 WHERE path = ?2 AND {field} IS NOT ?1");
        if conn.execute(&sql, params![value, path])? > 0 {
            updated.push(field.clone());
        }
    }
    if updated.is_empty() {
        return Ok(old);
    }
    conn.execute(
        "UPDATE projection SET update_time = ? WHERE path = ?",
        [&time::now(), path],
    )?;
    if updated.iter().any(|field| field != "display_name") {
        start_again(conn, path)?;
    }
    let new = get(conn, path)?;
    changes.update(path, name(&new), updated);
    Ok(new)
}

/// The state while the worker has not looked yet. One that comes for the first time stays `CREATING`. Without the old problems, the
/// worker tries at once.
fn start_again(conn: &Connection, path: &str) -> Result<(), Error> {
    conn.execute(
        "UPDATE projection SET problems = '[]', state = CASE WHEN must_delete THEN ? WHEN state = ? THEN state ELSE ? END
            WHERE path = ?",
        [
            row::name(State::DELETING),
            row::name(State::CREATING),
            row::name(State::UPDATING),
            path,
        ],
    )?;
    Ok(())
}

/// The filter, if `ListSongs` can use it now. A playlist in it can still go later.
fn check_filter(conn: &Connection, projection: &Projection) -> Result<String, Error> {
    let Some(filter) = &projection.filter else {
        let why = "A projection must have one. Use `true` for all songs.";
        return Err(error::invalid_field("filter", why));
    };
    let condition = filter::compile(conn, &song::TABLE, &Caller::server(), Some(filter))?;
    Ok(condition.filter)
}

fn sync(projection: &Projection) -> Option<&'static str> {
    let sync = projection.sync.and_then(|sync| sync.as_known());
    sync.map(row::name)
}

fn name(projection: &Projection) -> &str {
    let path = projection.path.as_deref().unwrap_or_default();
    let id = path.rsplit('/').next().unwrap_or_default();
    projection.display_name.as_deref().unwrap_or(id)
}
