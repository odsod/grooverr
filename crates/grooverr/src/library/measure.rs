//! The work of `LIBRARY_SYNC_MEASUREMENT`: measures the sync of each song that has no measurement yet (ADR-0051).

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use grooverr_core::id::sha256;
use grooverr_deadsync::sync::{METHOD, Measurable, MeasureError, Measured, measurable, measure};
use grooverr_proto::v1::song::{SyncMeasurement, sync_measurement::State};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    app::App,
    library,
    server::{
        caller::Caller,
        error::{self, Error},
        files::relative_in,
        problems,
        work::{End, Outcome, Progress, blocking},
    },
};

/// The limits of `null-or-die`.
const IN_SYNC_SECONDS: f64 = 0.004;
const CLEAR: f64 = 0.8;

/// A song without a measurement.
struct Todo {
    id: i64,
    path: String,
    simfile: String,
    simfile_time: String,
    offset_seconds: f64,
    /// How many are left, with this one.
    left: usize,
}

/// The files of a song, and what to measure in them.
struct Source {
    /// It is the same only for the same simfile and music.
    hash: String,
    /// The chart and its music, or why there is nothing to measure.
    found: Result<(Measurable, PathBuf), MeasureError>,
}

/// Measures one song after the other. It saves each, so that a stop loses at most one.
///
/// # Errors
///
/// If the database cannot be used.
pub(crate) async fn run(app: &App, progress: &Progress) -> Result<Outcome, Error> {
    let ended = |end| {
        Ok(Outcome {
            end,
            songs: None,
            next: None,
        })
    };
    let (mut last, mut done) = (0, 0);
    loop {
        let find = move |conn: &Connection| {
            let enabled = library::is_sync_measured(conn)?;
            Ok((enabled, next(conn, last)?))
        };
        let (enabled, todo) = app.db.read(find).await?;
        let Some(todo) = todo else {
            return ended(End::Done);
        };
        if !enabled || app.signals.stop.is_cancelled() {
            return ended(End::Stopped);
        }
        last = todo.id;
        let simfile = app.config.packs_dir.join(&todo.simfile);
        let root = app.config.packs_dir.clone();
        let read = {
            let simfile = simfile.clone();
            blocking(move || Ok(read(&root, &simfile))).await?
        };
        let source = match read {
            Ok(source) => source,
            Err(error) => {
                // Such as a disk that is gone. That says nothing about the song, so the next round tries it again.
                tracing::warn!(file = %simfile.display(), %error, "cannot read a song to measure it");
                continue;
            }
        };
        progress.start(false);
        progress.set_total(done + todo.left);
        measure_one(app, todo, simfile, source).await?;
        progress.add(1);
        done += 1;
    }
}

fn next(conn: &Connection, last: i64) -> Result<Option<Todo>, Error> {
    let sql = "SELECT id, path, simfile, simfile_time, ifnull(offset_seconds, 0) AS offset_seconds,
            (SELECT count(*) FROM song WHERE sync_measurement IS NULL AND id > ?1) AS left
        FROM song WHERE sync_measurement IS NULL AND id > ?1 ORDER BY id LIMIT 1";
    let todo = conn.prepare_cached(sql)?.query_row([last], |row| {
        Ok(Todo {
            id: row.get("id")?,
            path: row.get("path")?,
            simfile: row.get("simfile")?,
            simfile_time: row.get("simfile_time")?,
            offset_seconds: row.get("offset_seconds")?,
            left: row.get::<_, u32>("left")? as usize,
        })
    });
    Ok(todo.optional()?)
}

/// Reads the files of a song, without decoding its music.
fn read(root: &Path, simfile: &Path) -> io::Result<Source> {
    let content = fs::read(simfile)?;
    let why = |why: &str| MeasureError(why.to_owned());
    let found = match measurable(simfile) {
        Ok(Some(chart)) => match chart.music.clone() {
            // A simfile from the web can name any file of the server.
            Some(music) if relative_in(root, &music).is_some() => Ok((chart, music)),
            _ => Err(why("has no music file")),
        },
        Ok(None) => Err(why("has no steps")),
        Err(error) => Err(error),
    };
    let music = match &found {
        Ok((_, music)) => sha256(&fs::read(music)?),
        Err(_) => String::new(),
    };
    Ok(Source {
        hash: sha256(format!("{} {music}", sha256(&content)).as_bytes()),
        found,
    })
}

/// Measures a song, or takes what is known about the same files, such as after an upgrade or a new name of the pack.
async fn measure_one(app: &App, todo: Todo, simfile: PathBuf, source: Source) -> Result<(), Error> {
    let Source { hash, found } = source;
    let (wanted, file) = (hash.clone(), found.as_ref().map(|(_, music)| music.clone()));
    let file = file.unwrap_or(simfile);
    let known = app.db.read(move |conn| known(conn, &wanted)).await?;
    let is_known = known.is_some();
    let measured = match known {
        Some(known) => known,
        None => {
            blocking(move || Ok(found.and_then(|(chart, music)| measure(&chart, &music)))).await?
        }
    };
    let save = move |tx: &rusqlite::Transaction<'_>, _: &mut _| {
        if !is_known {
            save(tx, &hash, &measured)?;
        }
        let measurement = measurement(&todo, &file, &measured);
        let measurement =
            serde_json::to_string(&measurement).map_err(|error| error::internal(&error))?;
        // If the file changed meanwhile, this is not about the new one.
        tx.execute(
            "UPDATE song SET sync_measurement = ? WHERE path = ? AND simfile_time = ?",
            [&measurement, &todo.path, &todo.simfile_time],
        )?;
        Ok(())
    };
    app.db.write(&Caller::server(), save).await
}

fn known(conn: &Connection, hash: &str) -> Result<Option<Result<Measured, MeasureError>>, Error> {
    let sql = "SELECT bias_seconds, confidence, failure FROM sync_measurement WHERE files = ? AND method = ?";
    let known = conn
        .prepare_cached(sql)?
        .query_row(params![hash, METHOD], |row| {
            if let Some(failure) = row.get::<_, Option<String>>("failure")? {
                return Ok(Err(MeasureError(failure)));
            }
            Ok(Ok(Measured {
                bias_seconds: row.get("bias_seconds")?,
                confidence: row.get("confidence")?,
            }))
        });
    Ok(known.optional()?)
}

fn save(
    conn: &Connection,
    hash: &str,
    measured: &Result<Measured, MeasureError>,
) -> Result<(), Error> {
    let found = measured.as_ref().ok();
    conn.execute(
        "INSERT OR REPLACE INTO sync_measurement (files, method, bias_seconds, confidence, failure) VALUES (?, ?, ?, ?, ?)",
        params![
            hash,
            METHOD,
            found.map(|found| found.bias_seconds),
            found.map(|found| found.confidence),
            measured.as_ref().err().map(ToString::to_string),
        ],
    )?;
    Ok(())
}

/// What the API says about a song. `file` is the one that a failure is about.
fn measurement(
    todo: &Todo,
    file: &Path,
    measured: &Result<Measured, MeasureError>,
) -> SyncMeasurement {
    let Measured {
        bias_seconds,
        confidence,
    } = match measured {
        Ok(measured) => *measured,
        Err(error) => {
            let file = file.display().to_string();
            return SyncMeasurement {
                problems: vec![problems::invalid_file(&file, &error.to_string())],
                ..SyncMeasurement::default()
            };
        }
    };
    SyncMeasurement {
        state: Some(state(bias_seconds, confidence, is_mp3(file)).into()),
        offset_seconds: Some(to_milliseconds(todo.offset_seconds - bias_seconds)),
        bias_seconds: Some(bias_seconds),
        confidence: Some(confidence),
        ..SyncMeasurement::default()
    }
}

/// The measured values of MP3 files spread too much to suggest a change (ADR-0051).
fn is_mp3(music: &Path) -> bool {
    let extension = music.extension();
    extension.is_some_and(|extension| extension.eq_ignore_ascii_case("mp3"))
}

fn state(bias_seconds: f64, confidence: f64, is_mp3: bool) -> State {
    if confidence < CLEAR {
        State::UNCERTAIN
    } else if bias_seconds.abs() <= IN_SYNC_SECONDS {
        State::IN_SYNC
    } else if is_mp3 {
        State::UNCERTAIN
    } else {
        State::OUT_OF_SYNC
    }
}

/// Without `-0`, which would look strange.
fn to_milliseconds(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0 + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_milliseconds_are_in_sync() {
        assert_eq!(state(0.004, 0.8, false), State::IN_SYNC);
        assert_eq!(state(-0.004, 1.0, false), State::IN_SYNC);
        assert_eq!(state(0.0042, 1.0, false), State::OUT_OF_SYNC);
        assert_eq!(state(-0.0042, 1.0, false), State::OUT_OF_SYNC);
        assert_eq!(state(0.0, 0.79, false), State::UNCERTAIN);
    }

    #[test]
    fn an_mp3_is_never_surely_out_of_sync() {
        assert!(is_mp3(Path::new("Pack/Song/music.MP3")));
        assert!(!is_mp3(Path::new("Pack/mp3/music.ogg")));
        assert_eq!(state(0.009, 1.0, true), State::UNCERTAIN);
        assert_eq!(state(0.001, 1.0, true), State::IN_SYNC);
    }

    #[test]
    fn a_suggestion_has_whole_milliseconds() {
        assert_eq!(to_milliseconds(0.009 - 0.0092), 0.0);
        assert!(to_milliseconds(0.009 - 0.0092).is_sign_positive());
        assert_eq!(to_milliseconds(-0.1234), -0.123);
    }
}
