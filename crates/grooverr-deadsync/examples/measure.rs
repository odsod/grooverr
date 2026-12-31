//! Measures the movement in the charts of some packs, for `fit.py` of `movement-rating` (ADR-0043):
//! `cargo run --release --package grooverr-deadsync --example measure -- <folder of a pack>...`
//!
//! Each line is a chart: its pack, hash, level and rating without a limit, and the four numbers of each second.

use std::{
    collections::HashSet,
    env, fs,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};

use grooverr_deadsync::{movement::FeetReader, song::SongReader};
use grooverr_proto::v1::Chart;
use movement_rating::{measure, rate};

/// Shorter charts say too little.
const FEWEST_STEPS: i32 = 50;
/// They are hard because of how the arrows move, and not because of the steps.
const GIMMICKS: &[&str] = &[
    "xmod", "x-mod", "no cmod", "no c-mod", "nocmod", "noc-mod", "gimmick",
];

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    let mut songs = SongReader::default();
    let mut feet = FeetReader::default();
    let mut known = HashSet::new();
    for pack in env::args_os().skip(1).map(PathBuf::from) {
        let name = pack.file_name().unwrap_or_default().to_string_lossy();
        for simfile in simfiles(&pack)? {
            let Ok(read) = songs.read(&simfile) else {
                continue;
            };
            let extension = simfile.extension().unwrap_or_default().to_string_lossy();
            let landings = feet.read(&fs::read(&simfile)?, &extension.to_lowercase());
            for chart in &read.charts {
                let hash = chart.path.as_deref().unwrap_or_default();
                let hash = hash.trim_start_matches("charts/");
                let Some(landings) = landings.get(hash).filter(|_| is_fit(chart, &simfile)) else {
                    continue;
                };
                let (Some(seconds), Some(rating)) = (measure(landings), rate(landings)) else {
                    continue;
                };
                if !known.insert(hash.to_owned()) {
                    continue;
                }
                let level = chart.steps[0].level.unwrap_or_default();
                write!(out, "{name}\t{hash}\t{level}\t{rating:.4}\t")?;
                for [reuse, front, two, shared] in seconds {
                    write!(out, "{reuse:.5} {front:.5} {two:.5} {shared:.5} ")?;
                }
                writeln!(out)?;
            }
        }
    }
    out.flush()
}

/// The simfile of each song, `.ssc` before `.sm`, as in the game.
fn simfiles(pack: &Path) -> io::Result<Vec<PathBuf>> {
    let mut simfiles = Vec::new();
    for song in fs::read_dir(pack)? {
        let song = song?.path();
        if !song.is_dir() {
            continue;
        }
        let files = fs::read_dir(song)?.map(|file| file.map(|file| file.path()));
        let mut files = files.collect::<io::Result<Vec<_>>>()?;
        files.sort();
        let find = |extension: &str| {
            files.iter().find(|file| {
                file.extension()
                    .is_some_and(|name| name.eq_ignore_ascii_case(extension))
            })
        };
        simfiles.extend(find("ssc").or_else(|| find("sm")).cloned());
    }
    simfiles.sort();
    Ok(simfiles)
}

fn is_fit(chart: &Chart, simfile: &Path) -> bool {
    let Some(stats) = chart.stats.as_option() else {
        return false;
    };
    let steps = &chart.steps[0];
    let texts = [&chart.display_name, &steps.description, &steps.chart_name];
    let texts = texts.into_iter().flatten().map(String::as_str);
    let text = texts.chain(simfile.to_str()).collect::<Vec<_>>();
    let text = text.join(" ").to_lowercase();
    stats.step_count.unwrap_or_default() >= FEWEST_STEPS
        && stats.hand_share.is_some_and(|share| share < 0.1)
        && !GIMMICKS.iter().any(|gimmick| text.contains(gimmick))
}
