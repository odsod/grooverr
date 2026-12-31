//! `GetPublicationStats`: the plays of the charts of a publication, counted from the list of a site (ADR-0037).

use buffa_types::google::protobuf::Timestamp;
use grooverr_indexers::{Provides, indexers_that};
use grooverr_proto::v1::{PublicationStats, publication_stats};
use rusqlite::{Connection, OptionalExtension};

use crate::{
    app::App,
    indexer::{FetchError, answer},
    server::error::{self, Error},
};

const WEEK_SECONDS: i64 = 7 * 24 * 60 * 60;

struct Target {
    indexer: String,
    pack_id: String,
    /// Its plays in the last week, as the site counts them.
    expected: i32,
}

fn target(
    conn: &Connection,
    publication_path: &str,
    full_path: &str,
) -> Result<Option<Target>, Error> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM publication WHERE path = ?)",
        [publication_path],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(error::not_found(full_path));
    }
    let plays = indexers_that(Provides::PLAYS)
        .map(|info| info.id)
        .collect::<Vec<_>>();
    let mut statement = conn.prepare(
        "SELECT ranking, json_extract(entry, '$.path'),
                (SELECT ifnull(max(entry ->> 'playCount'), 0) FROM publication_ranking played
                    WHERE played.publication = publication_ranking.publication)
            FROM publication_ranking
            WHERE publication = ? ORDER BY ranking, position",
    )?;
    let rows = statement.query_map([publication_path], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, i32>(2)?,
        ))
    })?;
    let mut found = None;
    for row in rows {
        let (ranking, Some(entry_path), expected) = row? else {
            continue;
        };
        let Some(indexer) = ranking
            .strip_prefix("indexers/")
            .and_then(|rest| rest.split('/').next())
            .filter(|indexer| plays.contains(indexer))
        else {
            continue;
        };
        let Some(pack_id) = entry_path
            .rsplit('/')
            .next()
            .filter(|part| !part.is_empty())
        else {
            continue;
        };
        found = Some((format!("indexers/{indexer}"), pack_id.to_owned(), expected));
        break;
    }
    let Some((indexer, pack_id, expected)) = found else {
        return Ok(None);
    };
    let enabled: Option<bool> = conn
        .query_row(
            "SELECT enabled FROM indexer WHERE path = ?",
            [&indexer],
            |row| row.get(0),
        )
        .optional()?;
    if enabled != Some(true) {
        return Ok(None);
    }
    Ok(Some(Target {
        indexer,
        pack_id,
        expected,
    }))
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
        ..PublicationStats::default()
    };
    let Some(target) = target else {
        return Ok(stats);
    };
    let query = format!("plays:{}", target.pack_id);
    let indexer_path = target.indexer.clone();
    let result = answer::get(app, &indexer_path, &query, async move |info| {
        let site = app.indexers.site(info.id)?;
        site.plays(&target.pack_id, since_week(), target.expected)
            .await
    })
    .await;
    let plays = match result {
        Ok(answer) => {
            if answer.old {
                stats.unreachable.push(indexer_path.clone());
            }
            answer.value
        }
        Err(FetchError::Fault(error)) => return Err(error),
        Err(FetchError::Site(_) | FetchError::NotFound) => {
            stats.unreachable.push(indexer_path.clone());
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
    stats.indexer_stats.push(publication_stats::IndexerStats {
        indexer: Some(indexer_path),
        start_time: plays.start_time.into(),
        end_time: plays.end_time.into(),
        charts,
        ..publication_stats::IndexerStats::default()
    });
    stats.unreachable.sort();
    stats.unreachable.dedup();
    Ok(stats)
}
