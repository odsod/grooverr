//! Steps 4 and 5: the projections of a real library.

use std::{
    collections::BTreeSet,
    env, fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context, bail, ensure};
use deadsync_judge::JudgedPack;
use grooverr::server::start::start;
use serde_json::{Value as Json, json};

use crate::support::{Client, TestServer, config};

/// `validate --judge <folder>` writes all that the game finds.
pub const JUDGE: &str = "--judge";
/// `validate --serve <folder>` is a server with its files there, until it is killed.
pub const SERVE: &str = "--serve";

/// The most songs in a playlist.
const LIST: usize = 2000;
/// To build a projection of 20,000 songs on a slow disk.
const LIMIT: Duration = Duration::from_mins(15);

pub fn judge(folder: &Path) -> anyhow::Result<()> {
    let cache = tempfile::tempdir()?;
    let judged = deadsync_judge::load(folder, cache.path())?;
    for line in lines_of(&judged) {
        println!("{line}");
    }
    Ok(())
}

pub async fn serve(folder: &Path) -> anyhow::Result<()> {
    let running = start(config(folder)).await?;
    println!("{}", running.address);
    std::future::pending().await
}

/// What the game finds, one line for each pack and song, without the place of the folder.
fn lines_of(judged: &[JudgedPack]) -> BTreeSet<String> {
    let mut lines = BTreeSet::new();
    for pack in judged.iter().filter(|pack| !pack.songs.is_empty()) {
        let name = &pack.folder_name;
        lines.insert(format!(
            "{name:?}: {:?}, {:?}",
            pack.display_name, pack.sync
        ));
        for song in &pack.songs {
            let mut song = song.clone();
            let folder = song.simfile.parent().and_then(Path::file_name);
            let folder = folder.unwrap_or_default().to_string_lossy().into_owned();
            song.simfile = song.simfile.file_name().unwrap_or_default().into();
            lines.insert(format!("{name:?}, {folder:?}: {song:?}"));
        }
    }
    lines
}

/// What the game finds in a folder, from a process of its own.
fn judged_again(folder: &Path) -> anyhow::Result<BTreeSet<String>> {
    let output = Command::new(env::current_exe()?)
        .arg(JUDGE)
        .arg(folder)
        .stderr(Stdio::inherit())
        .output()?;
    ensure!(output.status.success(), "the judge failed");
    let lines = String::from_utf8(output.stdout)?;
    Ok(lines.lines().map(ToOwned::to_owned).collect())
}

/// Makes a projection with all songs. The game must find the same in it.
pub async fn check_all(
    server: TestServer,
    folder: &Path,
    judged: &[JudgedPack],
    differences: &mut Vec<String>,
) -> anyhow::Result<TestServer> {
    let all = json!({"id": "all", "projection": {"filter": "true"}});
    let start = Instant::now();
    call(server.admin(), "CreateProjection", all).await?;
    let made = settled(server.member(), "projections/all").await?;
    report("Projection of all", &made, start);
    let start = Instant::now();
    let path = json!({"path": "projections/all"});
    call(server.member(), "RefreshProjection", path.clone()).await?;
    settled(server.member(), "projections/all").await?;
    println!("Compared again without a change: {:.1?}", start.elapsed());

    let place = server.folder().join("projections/all");
    let (own, links) = space_of(&place)?;
    println!("Space: {} MB, and {links} links", own / 1_000_000);
    // Songs with a problem are in no projection. The game does not show them either.
    compare(
        "all",
        &lines_of(judged),
        &judged_again(&place)?,
        differences,
    );

    let start = Instant::now();
    call(server.admin(), "DeleteProjection", path.clone()).await?;
    while server
        .member()
        .call("GetProjection", path.clone())
        .await
        .is_ok()
    {
        ensure!(start.elapsed() < LIMIT, "the projection does not go");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!("Deleted: {:.1?}", start.elapsed());
    ensure!(!place.exists(), "the folder is still there");
    ensure!(folder.exists(), "the library is gone");
    Ok(server)
}

/// Changes the list of a projection with another sync, and kills the server in the middle.
pub async fn check_kill(
    server: TestServer,
    folder: &Path,
    judged: &[JudgedPack],
    differences: &mut Vec<String>,
) -> anyhow::Result<()> {
    let judged_songs = judged.iter().flat_map(|pack| {
        let folders = pack.songs.iter().filter_map(|song| song.simfile.parent());
        folders.filter_map(|song| {
            Some(format!(
                "{}/{}",
                pack.folder_name,
                song.file_name()?.to_str()?
            ))
        })
    });
    let songs = judged_songs.collect::<Vec<_>>();
    // The first list and the second one have a third in common.
    let size = LIST.min(songs.len() / 2);
    let (first, second) = (&songs[..size], &songs[size * 2 / 3..size * 5 / 3]);
    let list = server.folder().join("playlists/Validate.txt");
    fs::create_dir_all(list.parent().context("it has a folder")?)?;
    fs::write(&list, first.join("\n"))?;
    server.read_small_folders().await;
    let lists = server.list("ListPlaylists", json!({})).await;
    let playlist = lists[0]["path"].as_str().context("the list is there")?;
    let filter = format!("in_playlist(\"{playlist}\")");
    let game = json!({"id": "game", "projection": {"filter": filter, "sync": "NULL_SYNC"}});
    let start = Instant::now();
    call(server.admin(), "CreateProjection", game).await?;
    let made = settled(server.member(), "projections/game").await?;
    report("Projection with a sync", &made, start);

    let clients = [server.admin(), server.editor(), server.member()].map(Clone::clone);
    let files = server.stop().await;
    let mut child = Command::new(env::current_exe()?)
        .arg(SERVE)
        .arg(files.path())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut address = String::new();
    BufReader::new(child.stdout.take().context("it is piped")?).read_line(&mut address)?;
    let member = clients[2].at_address(address.trim().parse()?);
    fs::write(&list, second.join("\n"))?;
    let start = Instant::now();
    let left = loop {
        let now = call(
            &member,
            "GetProjection",
            json!({"path": "projections/game"}),
        )
        .await?;
        let left = now["pendingSongCount"].as_i64().unwrap_or_default();
        if now["state"] == "UPDATING" && left > 0 {
            // Somewhere in the middle, and not just at the start.
            tokio::time::sleep(Duration::from_millis(300)).await;
            break left;
        }
        if start.elapsed() > LIMIT {
            child.kill()?;
            bail!("the projection does not follow the list");
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    };
    child.kill()?;
    child.wait()?;
    let place = files.path().join("projections/game");
    let there = judged_again(&place)?.len();
    println!("Killed: {left} songs were left. The game finds {there} packs and songs");

    let server = TestServer::again(files, clients).await;
    // It is `UPDATING` in the database, so this waits for the end of the work.
    let made = settled(server.member(), "projections/game").await?;
    report("After the kill", &made, start);
    let in_list =
        json!({"parent": "packs/-", "include_copies": true, "max_page_size": 1, "filter": filter});
    let wanted = call(server.member(), "ListSongs", in_list).await?["totalSize"].clone();
    if made["songCount"] != wanted {
        differences.push(format!("{} songs, and not {wanted}", made["songCount"]));
    }
    // The songs are as in the library, and each pack has the sync of the projection.
    let found = judged_again(&place)?;
    let count = found
        .iter()
        .filter(|line| line.contains("JudgedSong"))
        .count();
    if json!(count) != wanted {
        differences.push(format!("The game finds {count} songs, and not {wanted}"));
    }
    let all = lines_of(judged);
    for line in &found {
        let is_right = if line.contains("JudgedSong") {
            all.contains(line)
        } else {
            line.ends_with("Some(\"NULL\")")
        };
        if !is_right {
            differences.push(format!("Not as in the library: {line}"));
        }
    }
    ensure!(folder.exists(), "the library is gone");
    server.running.stop().await
}

fn compare(
    what: &str,
    library: &BTreeSet<String>,
    projection: &BTreeSet<String>,
    differences: &mut Vec<String>,
) {
    for line in library.difference(projection) {
        differences.push(format!("Not in the projection {what}: {line}"));
    }
    for line in projection.difference(library) {
        differences.push(format!("Only in the projection {what}: {line}"));
    }
}

async fn call(client: &Client, method: &str, request: Json) -> anyhow::Result<Json> {
    let answer = client.call(method, request).await;
    answer.map_err(|error| anyhow::anyhow!("{method}: {error}"))
}

async fn settled(client: &Client, path: &str) -> anyhow::Result<Json> {
    let start = Instant::now();
    while start.elapsed() < LIMIT {
        let now = call(client, "GetProjection", json!({"path": path})).await?;
        if now["state"] == "ACTIVE" || now["state"] == "FAILED" {
            return Ok(now);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    bail!("{path} is not ready")
}

fn report(what: &str, made: &Json, start: Instant) {
    let time = start.elapsed();
    println!(
        "{what}: {} songs, {} in {time:.1?}",
        made["songCount"], made["state"]
    );
    for problem in made["problems"].as_array().into_iter().flatten() {
        println!("Problem: {}", problem["message"]);
    }
}

/// The bytes that only this folder has, and the number of hard links.
fn space_of(folder: &Path) -> anyhow::Result<(u64, usize)> {
    use std::os::unix::fs::MetadataExt;

    let (mut own, mut links) = (0, 0);
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let about = entry.metadata()?;
            if about.is_dir() {
                folders.push(entry.path());
            } else if about.nlink() > 1 {
                links += 1;
            } else {
                own += about.blocks() * 512;
            }
        }
    }
    Ok((own, links))
}
