//! `CourseService`: songs in a row from `.crs` files. The truth is in the files of the courses folder.

mod files;

use std::collections::HashMap;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::course as course_core;
use grooverr_proto::v1::{
    Course, CourseService, CreateCourseRequest, DeleteCourseRequest, Difficulty, ErrorReason,
    GetCourseRequest, ListCoursesRequest, ListCoursesResponse, UpdateCourseRequest,
    course::{Entry, entry::Pick},
};
use rusqlite::{Connection, OptionalExtension, Row};

pub use self::files::read_files;
use crate::{
    app::App,
    game,
    server::{
        caller::Caller,
        created,
        error::{self, Error, Mistake},
        files::file_name,
        filter::{self, Field, Kind, Table},
        mask,
        media::{self, MediaFile},
        page::Page,
        row,
        work::blocking,
    },
};

const SELECT: &str = "SELECT course.*, created.create_time FROM course LEFT JOIN created ON created.path = course.path";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "course.display_name",
            kind: Kind::Text,
        },
        Field {
            name: "game",
            sql: "course.game",
            kind: Kind::Path(Some(("game", "path"))),
        },
    ],
    functions: &[],
    lists: &[],
};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl CourseService for App {
    async fn get_course(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetCourseRequest>,
    ) -> ServiceResult<Course> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_courses(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListCoursesRequest>,
    ) -> ServiceResult<ListCoursesResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, &page);
        Response::ok(self.db.read(read).await?)
    }

    async fn create_course(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateCourseRequest>,
    ) -> ServiceResult<Course> {
        let course = request
            .to_owned_message()
            .course
            .into_option()
            .expect("required");
        let name = file_name("display_name", course.display_name.as_deref())?;
        let files = self.files.lock().await;
        let (game, entries) = (course.game.clone(), course.entries.clone());
        let file = format!("{name}.crs");
        let read = self.db.read(move |conn| {
            let (game, folders) = match game {
                Some(path) => {
                    let folders = game::folders_of(&game::get(conn, &path)?)?;
                    (path, folders)
                }
                None => game::default_of(conn, |folders| &folders.courses, "course.game")?,
            };
            check_free(conn, &files::path_of(&game, &file))?;
            Ok((game, folders, check_entries(conn, &entries)?))
        });
        let (game, folders, songs) = read.await?;
        let fields = mask::fields(None, &course);
        let made = blocking(move || {
            let (bytes, _) =
                course_core::update(b"", &course, &fields, &songs).map_err(fields_error)?;
            files::create(&files, &game, &folders, &name, &bytes)
        })
        .await?;
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            files::save(tx, &made)?;
            created::set(tx, &made.path)?;
            let name = made.course.display_name.as_deref().unwrap_or_default();
            changes.create(&made.path, name);
            get(tx, &made.path)
        });
        let created = created.await?;
        Response::ok(created)
    }

    async fn update_course(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateCourseRequest>,
    ) -> ServiceResult<Course> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let course = request.course.into_option().expect("required");
        let etag = course.etag.clone();
        let fields = mask::fields(request.update_mask.as_option(), &course);
        let files = self.files.lock().await;
        let wanted = path.clone();
        let known = self
            .db
            .read(move |conn| files::known(conn, &wanted))
            .await?;
        let known_etag = known.etag.clone();
        let current = blocking(move || files::read_again(&known)).await?;
        if etag.is_some_and(|etag| etag != current.etag) {
            let error = error::etag_mismatch(&current.path);
            if current.etag != known_etag {
                // Somebody changed the file a moment ago. The client must get that when it asks again.
                self.db
                    .write(&Caller::server(), move |tx, _| files::save(tx, &current))
                    .await?;
            }
            return Err(error.into());
        }
        if let Some(problem) = current.course.problems.first() {
            return Err(error::blocked_by_problem(problem.clone()).into());
        }
        let songs = if fields.iter().any(|field| field == "entries") {
            let entries = course.entries.clone();
            self.db
                .read(move |conn| check_entries(conn, &entries))
                .await?
        } else {
            HashMap::new()
        };
        let (changed, changed_fields) = blocking(move || {
            let (bytes, changed_fields) =
                course_core::update(&current.bytes, &course, &fields, &songs)
                    .map_err(fields_error)?;
            let changed = files::write(&files, current, &bytes)?;
            Ok::<_, Error>((changed, changed_fields))
        })
        .await?;
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            if changed.etag != known_etag {
                files::save(tx, &changed)?;
                let name = changed.course.display_name.as_deref().unwrap_or_default();
                changes.update(&changed.path, name, changed_fields);
            }
            get(tx, &changed.path)
        });
        let updated = updated.await?;
        Response::ok(updated)
    }

    async fn delete_course(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteCourseRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        let files = self.files.lock().await;
        let wanted = path.clone();
        let old = self
            .db
            .read(move |conn| files::known(conn, &wanted))
            .await?;
        let old = blocking(move || files::delete(&files, old)).await?;
        self.db
            .write(Caller::of(&ctx), move |tx, changes| {
                files::forget(tx, &old.path)?;
                let name = old.course.display_name.as_deref().unwrap_or_default();
                changes.delete(&old.path, name);
                Ok(())
            })
            .await?;
        Response::ok(Empty::default())
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Course> {
    let path = row.get::<_, String>("path")?;
    let url = |kind: &str| -> rusqlite::Result<Option<String>> {
        let file = row.get::<_, Option<String>>(kind)?;
        Ok(file.map(|_| media::url(&path, kind)))
    };
    let banner_url = url("banner")?;
    let background_url = url("background")?;
    Ok(Course {
        path: Some(path),
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        etag: row.get("etag")?,
        problems: row::problems(row)?,
        game: row.get("game")?,
        translit_title: row.get("translit_title")?,
        scripter: row.get("scripter")?,
        description: row.get("description")?,
        levels: row::json(row, "levels")?.unwrap_or_default(),
        life_count: row.get("life_count")?,
        endless: Some(row.get::<_, bool>("endless")?),
        banner_url,
        background_url,
        ..Course::default()
    })
}

/// Reads one course.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Course, Error> {
    let course = conn
        .query_row(&format!("{SELECT} WHERE course.path = ?"), [path], from_row)
        .optional()?;
    with_entries(conn, course.ok_or_else(|| error::not_found(path))?)
}

/// The file for `/media/{path}/{kind}`, if there is one.
///
/// # Errors
///
/// If the database cannot be read.
pub fn media_file(conn: &Connection, path: &str, kind: &str) -> Result<Option<MediaFile>, Error> {
    let file = match kind {
        "banner" => "banner",
        "background" => "background",
        _ => return Ok(None),
    };
    let root = files::known(conn, path)?.folders.courses;
    let sql = format!("SELECT ?1, {file} FROM course WHERE path = ?2");
    media::find(conn, &sql, [&root.display().to_string(), path])
}

fn with_entries(conn: &Connection, course: Course) -> Result<Course, Error> {
    let sql = "SELECT entry.rule, entry.unresolved, entry.difficulty, entry.min_level, entry.max_level,
            entry.modifiers, entry.gain_life_count, entry.gain_seconds,
            song.path AS song_path, song.display_name AS song_display_name, song.length_seconds,
            (SELECT json_group_array(json_object('chart', chart.path, 'stepsType', chart.steps_type,
                    'difficulty', steps.difficulty, 'level', steps.level) ORDER BY chart.steps_type, steps.level, steps.position)
                FROM steps JOIN chart ON chart.id = steps.chart
                WHERE steps.song = song.id AND (steps.difficulty = entry.difficulty
                    OR steps.level BETWEEN entry.min_level AND entry.max_level)) AS charts
        FROM course JOIN course_entry entry ON entry.course = course.id
            LEFT JOIN song ON song.path = (
                SELECT other.path FROM song other
                WHERE entry.song_folder IS NOT NULL
                    AND other.folder_name = entry.song_folder COLLATE NOCASE
                    AND (entry.pack_folder IS NULL OR other.pack_folder = entry.pack_folder COLLATE NOCASE)
                    AND other.pack IN (SELECT id FROM pack WHERE is_first)
                ORDER BY other.path LIMIT 1)
        WHERE course.path = ? ORDER BY entry.position";
    let mut entries = conn.prepare_cached(sql)?;
    let rows = entries.query_map([course.path.as_deref().unwrap_or_default()], entry_from_row)?;
    let entries = rows.collect::<Result<Vec<_>, _>>()?;
    let length_seconds = length_of(&entries);
    Ok(Course {
        entries,
        length_seconds,
        ..course
    })
}

/// The length of all songs, if it is known. The game skips a song that it does not have.
fn length_of(entries: &[Entry]) -> Option<i32> {
    entries
        .iter()
        .filter(|entry| !matches!(entry.pick, Some(Pick::UnresolvedSong(_))))
        .map(|entry| entry.length_seconds)
        .sum()
}

fn entry_from_row(row: &Row<'_>) -> rusqlite::Result<Entry> {
    let pick = if let Some(rule) = row.get::<_, Option<String>>("rule")? {
        Some(Pick::Rule(rule))
    } else if let Some(song) = row.get::<_, Option<String>>("song_path")? {
        Some(Pick::Song(song))
    } else {
        row.get::<_, Option<String>>("unresolved")?
            .map(Pick::UnresolvedSong)
    };
    let display_name = if matches!(&pick, Some(Pick::Song(_))) {
        row.get::<_, Option<String>>("song_display_name")?
    } else {
        None
    };
    Ok(Entry {
        display_name,
        difficulty: row::value::<Difficulty>(row, "difficulty")?,
        min_level: row.get("min_level")?,
        max_level: row.get("max_level")?,
        modifiers: row.get("modifiers")?,
        gain_life_count: row.get("gain_life_count")?,
        gain_seconds: row.get("gain_seconds")?,
        length_seconds: row.get("length_seconds")?,
        charts: row::json(row, "charts")?.unwrap_or_default(),
        pick,
        ..Entry::default()
    })
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    page: &Page,
) -> Result<ListCoursesResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let count = format!("SELECT count(*) FROM course WHERE {}", condition.sql);
    let limit = page.limit();
    let sql = format!(
        "{SELECT} WHERE {} ORDER BY course.display_name IS NULL, course.display_name COLLATE NOCASE, course.path
            {limit}",
        condition.sql
    );
    let found = page.read(conn, &count, &sql, &condition.values, from_row)?;
    let results = found.results.into_iter();
    let results = results.map(|course| with_entries(conn, course));
    Ok(ListCoursesResponse {
        results: results.collect::<Result<_, _>>()?,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListCoursesResponse::default()
    })
}

/// The path of the course file with this name, without the extension.
fn check_free(conn: &Connection, path: &str) -> Result<(), Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM course WHERE path = ?)";
    if conn.query_row(sql, [path], |row| row.get(0))? {
        return Err(error::already_exists(path));
    }
    Ok(())
}

/// Reads the folders of the songs that the entries name.
fn check_entries(
    conn: &Connection,
    entries: &[Entry],
) -> Result<HashMap<String, (String, String)>, Error> {
    let mut songs = HashMap::new();
    let mut find =
        conn.prepare_cached("SELECT pack_folder, folder_name FROM song WHERE path = ?")?;
    for entry in entries {
        let Some(Pick::Song(path)) = entry.pick.as_ref() else {
            continue;
        };
        if songs.contains_key(path) {
            continue;
        }
        let folders = find
            .query_row([path], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .optional()?;
        let folders = folders.ok_or_else(|| error::not_found(path))?;
        songs.insert(path.clone(), folders);
    }
    Ok(songs)
}

fn fields_error(mistakes: Vec<(String, String)>) -> Error {
    let mistakes = mistakes
        .into_iter()
        .map(|(field, description)| Mistake {
            field,
            reason: ErrorReason::INVALID_FIELD,
            description,
            suggestion: None,
        })
        .collect();
    error::invalid_fields(mistakes)
}
