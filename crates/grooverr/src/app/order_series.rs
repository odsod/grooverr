//! `OrderSeries`: a number at the start of the name of each series, in the files of all its packs (ADR-0034).

use std::{
    collections::{BTreeSet, HashSet},
    path::PathBuf,
};

use grooverr_deadsync::series::{LAST_POSITION, join};
use grooverr_proto::v1::{ErrorReason, OrderSeriesRequest, OrderSeriesResponse, Series};
use rusqlite::{Connection, params};

use super::App;
use crate::{
    favorite,
    pack::originals::{self, Planned},
    player, series,
    server::{
        caller::Caller,
        error::{self, Error, Mistake},
        work::blocking,
    },
};

/// What the call does.
struct Plan {
    answer: OrderSeriesResponse,
    planned: Planned,
    /// The packs that change.
    packs: Vec<PackChange>,
    /// The path and the name of each series that changes.
    series: BTreeSet<(String, String)>,
}

/// A pack whose number changes.
struct PackChange {
    id: i64,
    folder: PathBuf,
    position: Option<i32>,
}

/// Gives series a new order, in the files and in the index.
///
/// # Errors
///
/// If the request is wrong, or a file cannot be changed. Then nothing is changed.
pub(crate) async fn order_series(
    app: &App,
    caller: &Caller,
    request: OrderSeriesRequest,
) -> Result<OrderSeriesResponse, Error> {
    if request.validate_only.unwrap_or_default() {
        // It changes nothing, so it does not wait for a refresh.
        let plan = app.db.read(move |conn| plan(conn, &request)).await?;
        return Ok(plan.answer);
    }
    let _only_one = app.refreshing.lock().await;
    let files = app.files.lock().await;
    let plan = app.db.read(move |conn| plan(conn, &request)).await?;
    let Plan {
        answer,
        planned,
        packs,
        series,
    } = plan;
    if packs.is_empty() {
        return Ok(answer);
    }
    let written = {
        let files = files.clone();
        blocking(move || planned.apply(&files)).await
    };
    if let Err(error) = written {
        // It is taken back. If that failed too, the index must know.
        app.signals.refresh.wake();
        return Err(error);
    }
    app.db
        .write(caller, move |tx, changes| {
            let sql = "UPDATE pack SET series_position = ?, corrected = ? WHERE id = ?";
            let mut update = tx.prepare(sql)?;
            for pack in packs {
                let corrected = originals::pack_corrected(&pack.folder);
                update.execute(params![pack.position, corrected, pack.id])?;
            }
            for (path, name) in series {
                changes.update(&path, &name, vec!["position".to_owned()]);
            }
            Ok(())
        })
        .await?;
    // The hearts follow. It is the same as every 30 seconds, so nothing is lost if it fails here.
    let players = app.db.read(player::folders).await?;
    favorite::read_files(app, &files, Some(&players)).await?;
    Ok(answer)
}

fn plan(conn: &Connection, request: &OrderSeriesRequest) -> Result<Plan, Error> {
    let all = series::all(conn)?;
    let ordered = new_order(&all, request)?;
    let mut changed = Vec::new();
    for old in &all {
        let place = ordered.iter().position(|series| series.path == old.path);
        let position = place.and_then(|place| ordered[place].position);
        let sql = "SELECT pack.id, song_folder.directory, pack.place
            FROM pack JOIN song_folder ON song_folder.path = pack.song_folder
            WHERE pack.series = ? AND pack.series_position IS NOT ? ORDER BY pack.path";
        let mut packs = conn.prepare_cached(sql)?;
        let packs = packs.query_map(params![old.path, position], |row| {
            Ok(PackChange {
                id: row.get(0)?,
                folder: PathBuf::from(row.get::<_, String>(1)?).join(row.get::<_, String>(2)?),
                position,
            })
        })?;
        changed.push((old, position, packs.collect::<Result<Vec<_>, _>>()?));
    }
    changed.retain(|(_, _, packs)| !packs.is_empty());
    // After a stop in the middle, the same call must find those that it does not name in their old order. So the last one makes
    // room first when they move down, and the first one when they move up.
    changed.sort_by_key(|(old, position, _)| match position {
        Some(new) if old.position.is_none_or(|old| *new > old) => (0, -*new),
        Some(new) => (1, *new),
        None => (2, 0),
    });
    let name = |series: &Series| series.display_name.clone().unwrap_or_default();
    let texts = changed
        .iter()
        .flat_map(|(old, position, packs)| {
            let text = join(*position, &name(old));
            packs
                .iter()
                .map(move |pack| (pack.folder.clone(), text.clone()))
        })
        .collect::<Vec<_>>();
    let planned = originals::plan_series(&texts)?;
    let names = changed.iter().map(|(old, _, _)| name(old));
    favorite::check_series(conn, &names.collect())?;
    let series = changed
        .iter()
        .map(|(old, _, _)| (old.path.clone().unwrap_or_default(), name(old)))
        .collect();
    let packs = changed
        .into_iter()
        .flat_map(|(_, _, packs)| packs)
        .collect::<Vec<_>>();
    Ok(Plan {
        answer: OrderSeriesResponse {
            series: ordered,
            changed_pack_count: Some(i32::try_from(packs.len()).unwrap_or(i32::MAX)),
            ..OrderSeriesResponse::default()
        },
        planned,
        packs,
        series,
    })
}

/// The series that have a place after the call: those that it names, then the others that have one now.
fn new_order(all: &[Series], request: &OrderSeriesRequest) -> Result<Vec<Series>, Error> {
    let mut mistakes = Vec::new();
    let mut mistake = |field: String, description: String| {
        mistakes.push(Mistake {
            field,
            reason: ErrorReason::INVALID_FIELD,
            description,
            suggestion: None,
        });
    };
    let find = |path: &String| all.iter().find(|series| series.path.as_ref() == Some(path));
    let mut ordered = Vec::new();
    for (place, path) in request.series.iter().enumerate() {
        match find(path) {
            Some(series) => ordered.push(series.clone()),
            None => mistake(format!("series[{place}]"), no_series(path)),
        }
    }
    for (place, path) in request.unordered_series.iter().enumerate() {
        let field = format!("unordered_series[{place}]");
        if find(path).is_none() {
            mistake(field, no_series(path));
        } else if request.series.contains(path) {
            mistake(field, format!("`{path}` is in `series` too. Name it once."));
        }
    }
    let named = request.series.iter().chain(&request.unordered_series);
    let named = named.collect::<HashSet<_>>();
    let is_other = |series: &&Series| {
        series.position.is_some()
            && series
                .path
                .as_ref()
                .is_none_or(|path| !named.contains(path))
    };
    ordered.extend(all.iter().filter(is_other).cloned());
    for (series, position) in ordered.iter_mut().zip(1..) {
        series.position = Some(position);
    }
    if ordered.len() > usize::try_from(LAST_POSITION).unwrap_or_default() {
        let why = format!(
            "{} series would have a place, and there are {LAST_POSITION}. Name some that have one in `unordered_series`.",
            ordered.len()
        );
        mistake("series".to_owned(), why);
    }
    if mistakes.is_empty() {
        Ok(ordered)
    } else {
        Err(error::invalid_fields(mistakes))
    }
}

fn no_series(path: &str) -> String {
    format!("There is no `{path}`. ListSeries gives those that are there.")
}
