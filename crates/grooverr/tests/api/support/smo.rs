//! A fake `StepManiaOnline` site, with its pack list, pages and archive.

use std::{fmt::Write as _, fs};

use crate::support::{
    site::{FakeSite, Reply},
    songs::{TestSong, song_zip, zip_tree},
};

#[derive(Clone)]
pub struct SiteData {
    pub pack_list: String,
    pub details: String,
    pub credit: String,
    pub title: String,
    pub archive: Vec<u8>,
    pub pages: Vec<(String, String)>,
}

impl Default for SiteData {
    fn default() -> Self {
        Self {
            pack_list: pack_list(&[
                (1, "Alpha", 2, 1000, "null"),
                (2, "Beta", 5, 2000, "itg"),
                (3, "Gamma", 1, 500, "n/a"),
            ]),
            details: details(&[
                detail_row(2, "Beta", 5, 2000, 2026, 12, 2),
                detail_row(1, "Alpha", 2, 1000, 2026, 12, 1),
                detail_row(3, "Gamma", 1, 500, 2026, 11, 30),
            ]),
            credit: r#"{"results":[]}"#.to_owned(),
            title: r#"{"results":[]}"#.to_owned(),
            archive: song_zip("Alpha", &["One", "Two"]),
            pages: Vec::new(),
        }
    }
}

pub fn pack_list(rows: &[(u64, &str, i32, u64, &str)]) -> String {
    let mut text =
        String::from("ID, Pack Name, Song Count, Size, Sync, PackType, Substyle, Min Version\n");
    for (id, name, count, size, sync) in rows {
        let _ = writeln!(
            text,
            "{id}, \"{name}\", {count}, {size}, {sync}, pad, technical, Stepmania 5"
        );
    }
    text
}

pub fn detail_row(
    id: u64,
    name: &str,
    count: i32,
    size: u64,
    year: i32,
    month: i32,
    day: i32,
) -> String {
    let date = format!("{year:04}-{month:02}-{day:02}");
    format!(
        r#"["<span></span>","<a href=\"/pack/{id}\">{name}</a>","<span data-sort=\"{size}\">x</span>","<span>{count}</span>","<span></span>","<span>{date}</span>","<a></a>"]"#
    )
}

pub fn details(rows: &[String]) -> String {
    format!(r#"{{"data":[{}]}}"#, rows.join(","))
}

pub fn handler(data: SiteData) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |path| {
        if path == "/api/packs" {
            Reply::ok(data.pack_list.clone())
        } else if path.starts_with("/api/packs/datatables") {
            Reply::ok(data.details.clone())
        } else if path.starts_with("/api/search/?query=") {
            if path.contains("type=credit") {
                Reply::ok(data.credit.clone())
            } else {
                Reply::ok(data.title.clone())
            }
        } else if path.starts_with("/download/pack/") {
            Reply::ok(data.archive.clone())
        } else if let Some((_, body)) = data.pages.iter().find(|(page, _)| page == path) {
            Reply::ok(body.clone())
        } else {
            Reply::status(404)
        }
    }
}

pub struct SmoRow<'a> {
    pub id: u64,
    pub title: &'a str,
    pub artist: Option<&'a str>,
    pub length: &'a str,
    pub bpm: &'a str,
    pub credit: &'a str,
    pub styles: &'a str,
    pub meters: &'a str,
}

pub fn smo_pack_page(name: &str, rows: &[SmoRow<'_>]) -> String {
    let mut body = String::new();
    for row in rows {
        let artist = row.artist.map_or_else(String::new, |artist| {
            format!(r#"<span class="small translatable text-gray-400">{artist}</span>"#)
        });
        let styles = row
            .styles
            .split(',')
            .map(|style| format!("&#x27;{}&#x27;", style.trim()))
            .collect::<Vec<_>>()
            .join(", ");
        write!(
            body,
            r#"<tr><td><img src="/media/images/nobanner.png"></td>
            <td><a href="/song/{id}">{title}</a>{artist}</td>
            <td></td><td>{length}</td><td>{bpm}</td><td>{credit}</td>
            <td data-sort="[{styles}]"></td><td>{meters}</td></tr>"#,
            id = row.id,
            title = row.title,
            length = row.length,
            bpm = row.bpm,
            credit = row.credit,
            meters = row.meters,
        )
        .unwrap();
    }
    format!(
        r#"<html><body><h5 class="card-title mb-0 text-truncate">{name}</h5>
        <h5 class="card-title">2026-12-29</h5><table>{body}</table></body></html>"#
    )
}

pub fn smo_tab(style: &str, charts: &[(&str, i32)]) -> String {
    let mut labels = String::new();
    for (difficulty, level) in charts {
        write!(
            labels,
            r#"<label class="
             btn btn-sm
             " for="button-0">
             {difficulty} {level}
            </label>"#
        )
        .unwrap();
    }
    format!(
        r#"<div class="tab-content" id="{style}StyleContent">
        <div class="tab-pane p-0 fade show" id="{style}" role="tablist">{labels}</div></div>"#
    )
}

pub fn smo_song_page(
    title: &str,
    artist: &str,
    pack_id: u64,
    pack_name: &str,
    tabs: &[String],
) -> String {
    format!(
        r#"<html><body>
        <a class="btn btn-link" href="/pack/{pack_id}"><span class="me-2">←</span>Back to {pack_name}</a>
        <a href="/download/pack/{pack_id}/">Download Pack</a>
        <h5 class="card-title mb-0 d-flex align-items-center">{title} - {artist}</h5>
        <label>Outside 99</label>{tabs}</body></html>"#,
        tabs = tabs.concat()
    )
}

fn alpha_rows() -> [SmoRow<'static>; 2] {
    [
        SmoRow {
            id: 91,
            title: "First Song",
            artist: Some("Artist One"),
            length: "1:52",
            bpm: "150-190",
            credit: "Charter One",
            styles: "dance-single, dance-double",
            meters: "3, 9",
        },
        SmoRow {
            id: 92,
            title: "Second Song",
            artist: None,
            length: "2:00",
            bpm: "131",
            credit: "",
            styles: "dance-single",
            meters: "4, 17",
        },
    ]
}

pub fn smo_alpha_site() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    smo_alpha_site_with(None)
}

pub fn smo_alpha_site_with(
    archive: Option<Vec<u8>>,
) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let rows = alpha_rows();
    let pack_page = smo_pack_page("Alpha", &rows);
    let song_page = smo_song_page(
        "First Song",
        "Artist One",
        1,
        "Alpha",
        &[
            smo_tab("dance-single", &[("Beginner", 3), ("Challenge", 12)]),
            smo_tab("dance-double", &[("Hard", 9)]),
        ],
    );
    let mut data = SiteData {
        pages: vec![
            ("/pack/1".to_owned(), pack_page),
            ("/song/91".to_owned(), song_page),
        ],
        ..SiteData::default()
    };
    if let Some(archive) = archive {
        data.archive = archive;
    }
    handler(data)
}

/// A small pack with two songs, with sample times on the first song.
pub fn sample_archive(pack: &str) -> Vec<u8> {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join(pack);
    TestSong::new("First Song").write(&folder);
    TestSong::new("Second Song").write(&folder);
    let simfile = folder.join("First Song/song.sm");
    let text = fs::read_to_string(&simfile)
        .unwrap()
        .replace("#BPMS:", "#SAMPLESTART:0.5;\n#SAMPLELENGTH:1.0;\n#BPMS:");
    fs::write(&simfile, text).unwrap();
    zip_tree(tmp.path())
}

/// A site with one pack of two songs and an archive of the pack.
pub fn smo_pack_site(pack: &str, id: u64) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let rows = alpha_rows();
    let count = i32::try_from(rows.len()).unwrap_or(i32::MAX);
    let pack_page = smo_pack_page(pack, &rows);
    let song_page = smo_song_page(
        rows[0].title,
        rows[0].artist.unwrap_or_default(),
        id,
        pack,
        &[smo_tab(
            "dance-single",
            &[("Beginner", 3), ("Challenge", 12)],
        )],
    );
    let data = SiteData {
        pack_list: pack_list(&[(id, pack, count, 1000, "null")]),
        details: details(&[detail_row(id, pack, count, 1000, 2026, 12, 1)]),
        archive: sample_archive(pack),
        pages: vec![
            (format!("/pack/{id}"), pack_page),
            (format!("/song/{}", rows[0].id), song_page),
        ],
        ..SiteData::default()
    };
    handler(data)
}

pub fn pack_ranges(site: &FakeSite) -> Vec<Option<String>> {
    site.asked()
        .into_iter()
        .filter(|asked| asked.path == "/download/pack/1/")
        .map(|asked| asked.range)
        .collect()
}
