//! `GetPublicationStats`: the plays of the charts of a publication, counted from the list of a site (ADR-0037).

use buffa_types::google::protobuf::Timestamp;
use grooverr_core::id;
use grooverr_proto::v1::{PublicationStats, publication_stats};
use grooverr_sites::Provides;
use rusqlite::{Connection, OptionalExtension};

use crate::{
    app::App,
    server::{
        error::{self, Error},
        row,
    },
    site::{self, FetchError, answer},
};

const WEEK_SECONDS: i64 = 7 * 24 * 60 * 60;

struct Target {
    site: String,
    pack_id: String,
    /// Its plays in the last week, as the site counts them.
    expected: i32,
}

fn target(
    conn: &Connection,
    publication_path: &str,
    full_path: &str,
) -> Result<Option<Target>, Error> {
    let found = conn
        .query_row(
            "SELECT site_packs, ifnull(value ->> 'arrowcloudWeeklyPlayCount', 0) FROM publication WHERE path = ?",
            [publication_path],
            |row| Ok((row::json::<Vec<(String, String)>>(row, "site_packs")?, row.get(1)?)),
        )
        .optional()?;
    let Some((site_packs, expected)) = found else {
        return Err(error::not_found(full_path));
    };
    for (site, pack_id) in site_packs.unwrap_or_default() {
        let counts =
            grooverr_sites::info(&site).is_some_and(|info| info.gives(Provides::PLAY_COUNTS));
        if counts && site::get(conn, &site)?.enabled == Some(true) {
            return Ok(Some(Target {
                site,
                pack_id,
                expected,
            }));
        }
    }
    Ok(None)
}

pub(crate) fn since_week() -> Timestamp {
    let now = Timestamp::now();
    Timestamp {
        seconds: now.seconds.saturating_sub(WEEK_SECONDS),
        nanos: now.nanos,
        ..Timestamp::default()
    }
}

/// Gets the stats of one publication.
///
/// # Errors
///
/// `NOT_FOUND` if the publication is not there.
pub(crate) async fn get(app: &App, path: &str) -> Result<PublicationStats, Error> {
    let publication_path = path
        .strip_suffix("/stats")
        .ok_or_else(|| error::not_found(path))?
        .to_owned();
    let target = app
        .db
        .read({
            let publication_path = publication_path.clone();
            let path = path.to_owned();
            move |conn| target(conn, &publication_path, &path)
        })
        .await?;
    let mut stats = PublicationStats {
        path: Some(path.to_owned()),
        publication: id::parent(path),
        ..PublicationStats::default()
    };
    let Some(target) = target else {
        return Ok(stats);
    };
    let query = format!("plays:{}", target.pack_id);
    let site_path = target.site.clone();
    let result = answer::get(app, &site_path, &query, async move |info| {
        let site = app.readers.site(info.id)?;
        site.plays(&target.pack_id, since_week(), target.expected)
            .await
    })
    .await;
    let plays = match result {
        Ok(answer) => {
            if answer.old {
                stats.unreachable.push(site_path.clone());
            }
            answer.value
        }
        Err(FetchError::Fault(error)) => return Err(error),
        Err(FetchError::Site(_) | FetchError::NotFound) => {
            stats.unreachable.push(site_path.clone());
            stats.unreachable.sort();
            stats.unreachable.dedup();
            return Ok(stats);
        }
    };
    let counts = plays.charts;
    let charts = app
        .db
        .read(move |conn| {
            let mut statement = conn.prepare("SELECT path FROM chart WHERE path = ?")?;
            let mut charts = Vec::with_capacity(counts.len());
            for count in counts {
                let chart_path = format!("charts/{}", count.hash);
                let found = statement
                    .query_row([&chart_path], |row| row.get::<_, String>(0))
                    .optional()?;
                let (chart, unresolved_chart) = match found {
                    Some(path) => (Some(path), None),
                    None => (None, Some(count.hash)),
                };
                charts.push(publication_stats::Chart {
                    display_name: Some(count.title),
                    chart,
                    unresolved_chart,
                    level: count.level,
                    play_count: Some(count.play_count),
                    player_count: Some(count.player_count),
                    ..publication_stats::Chart::default()
                });
            }
            Ok(charts)
        })
        .await?;
    stats.site_stats.push(publication_stats::SiteStats {
        site: Some(site_path),
        start_time: plays.start_time.into(),
        end_time: plays.end_time.into(),
        charts,
        ..publication_stats::SiteStats::default()
    });
    stats.unreachable.sort();
    stats.unreachable.dedup();
    Ok(stats)
}
