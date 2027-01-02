//! `SiteProfileService`: the players of sites such as `ArrowCloud`, and whose plays Grooverr reads (ADR-0046).

pub(crate) mod changed;
pub(crate) mod reading;

use buffa_types::google::protobuf::Timestamp;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{id, text};
use grooverr_proto::v1::{
    GetSiteProfileRequest, ListSiteProfilesRequest, ListSiteProfilesResponse,
    RefreshSiteProfileRequest, SiteProfile, SiteProfileService, UpdateSiteProfileRequest,
    site::Provides, site_profile::State,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        filter::{self, Argument, Field, Function, Kind, Order, Table},
        list, mask,
        page::Page,
        row, time,
    },
    site::{self, FetchError},
};

/// Only players that somebody chose have a row, so each of them is read.
const SELECT: &str = "SELECT site_profile.*,
    CASE
        WHEN problems <> '[]' THEN 'FAILED'
        WHEN read_time IS NULL THEN 'INITIALIZING'
        WHEN next_page IS NOT NULL OR refresh_time > start_time THEN 'UPDATING'
        ELSE 'ACTIVE'
    END AS state
    FROM site_profile";

const LAST_RECEIVE_TIME: &str =
    "strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(value, '$.lastReceiveTime'))";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "site",
            sql: "json_extract(value, '$.site')",
            kind: Kind::Path(None),
        },
        Field {
            name: "display_name",
            sql: "json_extract(value, '$.displayName')",
            kind: Kind::Text,
        },
        Field {
            name: "region_code",
            sql: "json_extract(value, '$.regionCode')",
            kind: Kind::Text,
        },
        Field {
            name: "play_count",
            sql: "json_extract(value, '$.playCount')",
            kind: Kind::Number,
        },
        Field {
            name: "last_receive_time",
            sql: LAST_RECEIVE_TIME,
            kind: Kind::Time,
        },
        Field {
            name: "state",
            sql: "json_extract(value, '$.state')",
            kind: Kind::Name(filter::names::<State>),
        },
        Field {
            name: "monitored",
            sql: "ifnull(json_extract(value, '$.monitored'), FALSE)",
            kind: Kind::Flag,
        },
    ],
    functions: &[Function {
        name: "search",
        arguments: [Some(Argument::SiteWords), None, None],
        // The sites have done it.
        sql: "? IS NOT NULL",
        number: false,
        order: None,
    }],
    lists: &[],
};

const ORDERS: &[Order] = &[
    (
        "display_name",
        "json_extract(value, '$.displayName') COLLATE NOCASE",
    ),
    ("play_count", "json_extract(value, '$.playCount')"),
    ("last_receive_time", LAST_RECEIVE_TIME),
];

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl SiteProfileService for App {
    async fn get_site_profile(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetSiteProfileRequest>,
    ) -> ServiceResult<SiteProfile> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(fetch(self, &path).await?)
    }

    async fn list_site_profiles(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListSiteProfilesRequest>,
    ) -> ServiceResult<ListSiteProfilesResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let parent = request.parent.expect("required");
        let filter = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&parent, &filter, &order_by],
        )?;
        let read = move |conn: &Connection| {
            let condition = filter::compile(conn, &TABLE, &caller, Some(&filter))?;
            let sites = if parent == "sites/-" {
                let all = site::list(conn)?.into_iter();
                all.filter(|site| site.enabled == Some(true))
                    .filter_map(|site| site.path)
                    .filter(|path| has_players(path))
                    .collect()
            } else {
                vec![site::get(conn, &parent)?.path.expect("always set")]
            };
            let sites: Vec<String> = sites;
            let mut chosen = list(conn)?;
            chosen.retain(|player| sites.iter().any(|site| is_of(player, site)));
            Ok((condition, sites, chosen))
        };
        let (condition, sites, chosen) = self.db.read(read).await?;
        let (players, unreachable) = match &condition.search {
            None => (chosen, Vec::new()),
            Some(words) => search(self, &sites, words, &chosen).await?,
        };
        let read = move |conn: &Connection| {
            list::read(conn, &players, &condition, &order_by, ORDERS, &page)
        };
        let found = self.db.read(read).await?;
        Response::ok(ListSiteProfilesResponse {
            results: found.results,
            next_page_token: found.next_token,
            total_size: found.total_size,
            unreachable,
            ..ListSiteProfilesResponse::default()
        })
    }

    async fn update_site_profile(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateSiteProfileRequest>,
    ) -> ServiceResult<SiteProfile> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let new = request.site_profile.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &new);
        let old = fetch(self, &path).await?;
        let monitored = new.monitored.unwrap_or(false);
        if !fields.iter().any(|field| field == "monitored") || old.monitored == Some(monitored) {
            return Response::ok(old);
        }
        let wanted = path.clone();
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            save(tx, &old)?;
            let sql = "UPDATE site_profile SET monitored = ?, update_time = ? WHERE path = ?";
            tx.execute(sql, params![monitored, time::now(), wanted])?;
            let player = get(tx, &wanted)?;
            let name = player.display_name.as_deref().unwrap_or_default();
            changes.update(&wanted, name, vec!["monitored".to_owned()]);
            // One that nobody needs any more has no row after this.
            forget_others(tx)?;
            let state = if monitored {
                player.state
            } else {
                found(tx, &wanted)?.and_then(|player| player.state)
            };
            Ok(SiteProfile { state, ..player })
        });
        let updated = updated.await?;
        wake(self, &path);
        Response::ok(updated)
    }

    async fn refresh_site_profile(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RefreshSiteProfileRequest>,
    ) -> ServiceResult<SiteProfile> {
        let path = request.to_owned_message().path.expect("required");
        let wanted = path.clone();
        let refresh = move |tx: &rusqlite::Transaction<'_>, _: &mut Changes| {
            let sql = "UPDATE site_profile SET refresh_time = ? WHERE path = ?";
            if tx.execute(sql, [&time::now(), &wanted])? == 0 {
                let why = "Grooverr does not read this player. Set `monitored`, or link a player to them first.";
                return Err(error::invalid_field("path", why));
            }
            get(tx, &wanted)
        };
        let updated = self.db.write(Caller::of(&ctx), refresh).await?;
        wake(self, &path);
        Response::ok(updated)
    }
}

/// If this site has players.
fn has_players(site: &str) -> bool {
    grooverr_sites::info(site).is_some_and(|info| info.gives(Provides::PROFILES))
}

fn is_of(player: &SiteProfile, site: &str) -> bool {
    player
        .path
        .as_deref()
        .and_then(parts)
        .is_some_and(|(of, _)| of == site)
}

/// The path of the site, and the ID of the player there.
pub(crate) fn parts(path: &str) -> Option<(&str, &str)> {
    path.split_once("/profiles/")
}

/// Lets the worker of the site look for players to read.
pub(crate) fn wake(app: &App, path: &str) {
    if let Some((site, _)) = parts(path) {
        app.signals.wake_site(site);
    }
}

/// Reads a player from the database, or asks the site for one that nobody chose.
///
/// # Errors
///
/// `NOT_FOUND`, or `BLOCKED_BY_PROBLEM` if the site does not answer.
pub(crate) async fn fetch(app: &App, path: &str) -> Result<SiteProfile, Error> {
    let wanted = path.to_owned();
    if let Some(player) = app.db.read(move |conn| found(conn, &wanted)).await? {
        return Ok(player);
    }
    let (site, id) = parts(path).ok_or_else(|| error::not_found(path))?;
    if !has_players(site) {
        return Err(error::not_found(path));
    }
    let asked = site::ask(app, site, async |info| {
        app.readers.site(info.id)?.player_plays(id, 1).await
    });
    let page = asked.await.map_err(|failure| failure.into_error(path))?;
    // The site can have another form of the same ID.
    if page.player.path.as_deref() != Some(path) {
        return Err(error::not_found(path));
    }
    Ok(SiteProfile {
        monitored: Some(false),
        ..page.player
    })
}

/// Asks the sites for all who have this name, the best match first. Those that are chosen have their state.
async fn search(
    app: &App,
    sites: &[String],
    words: &str,
    chosen: &[SiteProfile],
) -> Result<(Vec<SiteProfile>, Vec<String>), Error> {
    let (mut players, mut unreachable) = (Vec::new(), Vec::new());
    for site in sites {
        let asked = site::ask(app, site, async |info| {
            app.readers.site(info.id)?.find_players(words).await
        });
        match asked.await {
            Ok(found) => players.extend(found),
            Err(FetchError::Fault(error)) => return Err(error),
            Err(_) => unreachable.push(site.clone()),
        }
    }
    for player in &mut players {
        let known = chosen.iter().find(|known| known.path == player.path);
        player.monitored = Some(known.is_some_and(|known| known.monitored == Some(true)));
        if let Some(known) = known {
            player.state = known.state;
            player.problems.clone_from(&known.problems);
            player.read_time = known.read_time.clone();
            player.update_time = known.update_time.clone();
            player.region_code.clone_from(&known.region_code);
        }
    }
    let words = text::fold(words);
    players.sort_by_cached_key(|player| {
        let name = text::fold(player.display_name.as_deref().unwrap_or_default());
        let plays = player.play_count.unwrap_or_default();
        (
            name != words,
            !name.starts_with(&words),
            std::cmp::Reverse(plays),
        )
    });
    Ok((players, unreachable))
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<SiteProfile> {
    Ok(SiteProfile {
        path: row.get("path")?,
        site: row.get::<_, String>("path").map(|path| id::parent(&path))?,
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        state: row::value::<State>(row, "state")?,
        problems: row::problems(row)?,
        page_url: row.get("page_url")?,
        region_code: row.get("region_code")?,
        play_count: row.get("play_count")?,
        last_receive_time: row::time(row, "last_receive_time")?.into(),
        monitored: row.get("monitored")?,
        read_time: row::time(row, "read_time")?.into(),
        ..SiteProfile::default()
    })
}

/// A player that somebody chose, if it is one.
fn found(conn: &Connection, path: &str) -> Result<Option<SiteProfile>, Error> {
    let sql = format!("{SELECT} WHERE path = ?");
    Ok(conn.query_row(&sql, [path], from_row).optional()?)
}

/// Reads a player that somebody chose.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn get(conn: &Connection, path: &str) -> Result<SiteProfile, Error> {
    found(conn, path)?.ok_or_else(|| error::not_found(path))
}

/// All players that somebody chose, by name.
fn list(conn: &Connection) -> Result<Vec<SiteProfile>, Error> {
    let mut players = conn.prepare(&format!(
        "{SELECT} ORDER BY display_name COLLATE NOCASE, path"
    ))?;
    let players = players.query_map([], from_row)?;
    Ok(players.collect::<Result<_, _>>()?)
}

/// Saves what a site says of a player. The rest of the row stays.
pub(crate) fn save(conn: &Connection, player: &SiteProfile) -> Result<(), Error> {
    let last = player.last_receive_time.as_option().and_then(text_of);
    let sql = "INSERT INTO site_profile (path, display_name, page_url, region_code, play_count, last_receive_time)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)
        ON CONFLICT (path) DO UPDATE SET display_name = ?2, page_url = ?3, region_code = ?4, play_count = ?5,
            last_receive_time = ifnull(?6, last_receive_time)";
    conn.execute(
        sql,
        params![
            player.path,
            player.display_name,
            player.page_url,
            player.region_code,
            player.play_count,
            last,
        ],
    )?;
    Ok(())
}

/// A time of a message, as the database has it.
pub(crate) fn text_of(at: &Timestamp) -> Option<String> {
    let at = std::time::SystemTime::try_from(at.clone()).ok()?;
    Some(time::text(jiff::Timestamp::try_from(at).ok()?))
}

/// Deletes the players that nobody chooses any more, with their plays.
pub(crate) fn forget_others(conn: &Connection) -> Result<(), Error> {
    let sql = "DELETE FROM site_profile
        WHERE NOT monitored AND path NOT IN (SELECT site_profile FROM player_link)";
    conn.execute(sql, [])?;
    Ok(())
}
