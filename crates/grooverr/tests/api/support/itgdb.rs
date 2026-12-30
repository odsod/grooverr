//! A fake `ITGdb` site, with its pack list and pack pages.

use std::fmt::Write as _;

use super::site::{Asked, FakeSite, Reply};

/// What the fake site answers.
#[derive(Clone)]
pub struct ItgdbData {
    /// The page of the newest packs.
    pub newest: String,
    /// The page of a search.
    pub search: String,
    /// The pack pages, by their path such as `/packs/1/`.
    pub pages: Vec<(String, String)>,
}

/// One song in a made-up pack page.
pub struct ItgdbSong<'a> {
    pub id: u64,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub artist: &'a str,
    /// The value of `data-sort-key` on the length, in seconds.
    pub length: &'a str,
    pub bpm: &'a str,
    /// Levels for Singles: N, E, M, H, X, Ed.
    pub singles: [Option<i32>; 6],
    /// Levels for Doubles: E, M, H, X, Ed.
    pub doubles: [Option<i32>; 5],
}

pub fn song<'a>(
    id: u64,
    title: &'a str,
    subtitle: &'a str,
    artist: &'a str,
    length: &'a str,
    bpm: &'a str,
) -> ItgdbSong<'a> {
    ItgdbSong {
        id,
        title,
        subtitle,
        artist,
        length,
        bpm,
        singles: [None; 6],
        doubles: [None; 5],
    }
}

impl ItgdbSong<'_> {
    pub fn singles(mut self, levels: &[(usize, i32)]) -> Self {
        for &(slot, level) in levels {
            self.singles[slot] = Some(level);
        }
        self
    }

    pub fn doubles(mut self, levels: &[(usize, i32)]) -> Self {
        for &(slot, level) in levels {
            self.doubles[slot] = Some(level);
        }
        self
    }
}

pub fn pack_list(rows: &[(u64, &str, &str, i32)]) -> String {
    let mut body = String::new();
    for (id, name, date, songs) in rows {
        let meters = "<td class=\"song-meter\"></td>".repeat(11);
        write!(
            body,
            r#"<tr>
  <td class="bn-cell"></td>
  <td class="lh-sm text-start"><a href="/packs/{id}/">{name}</a></td>
  <td>Some Author</td>
  <td class="text-start small">
    <span class="opacity-50"><i class="bi-calendar3"></i>&nbsp;</span>
    {date}
    <br />
    {songs}
    <span class="opacity-50">songs</span>
  </td>
  {meters}
</tr>"#
        )
        .unwrap();
    }
    format!(
        r"<!DOCTYPE html><html><body><table><thead><tr><th>Pack name</th></tr></thead><tbody>{body}</tbody></table></body></html>"
    )
}

pub fn pack_page(
    name: &str,
    date: &str,
    links: &[(&str, &str)],
    songs: &[ItgdbSong<'_>],
) -> String {
    let mut link_html = String::new();
    for (index, (label, href)) in links.iter().enumerate() {
        if index > 0 {
            link_html.push_str(" &#x2022; ");
        }
        write!(
            link_html,
            r#"<a href="{href}" target="_blank" rel="noopener noreferrer nofollow">{label}</a>"#
        )
        .unwrap();
    }
    let mut song_rows = String::new();
    for song in songs {
        let mut meters = String::new();
        for level in song.singles {
            meters.push_str(&meter(song.id, level, "single"));
        }
        for level in song.doubles {
            meters.push_str(&meter(song.id, level, "double"));
        }
        write!(
            song_rows,
            r#"<tr>
  <td class="bn-cell"></td>
  <td class="lh-sm text-start">
    <span data-sort-key="1"><a href="/songs/{id}/">{title} <span class="song-subtitle">{subtitle}</span></a><br />
    <span class="song-artist text-muted">{artist}</span></span>
  </td>
  <td><span data-sort-key="{length}">1:00</span></td>
  <td><span data-sort-key="{bpm}">{bpm}</span></td>
  {meters}
</tr>"#,
            id = song.id,
            title = song.title,
            subtitle = song.subtitle,
            artist = song.artist,
            length = song.length,
            bpm = song.bpm,
        )
        .unwrap();
    }
    format!(
        r#"<!DOCTYPE html><html><body>
<h1 class="text-center mb-4">{name}</h1>
<table class="table table-sm info-table">
  <tr><th scope="row">Author(s)</th><td>Some Author</td></tr>
  <tr><th scope="row">Release date</th><td>{date}</td></tr>
  <tr><th scope="row">Songs</th><td>{count}</td></tr>
</table>
<p class="mb-1">{link_html}</p>
<table><thead><tr><th>Song</th><th>Length</th><th>BPM</th></tr></thead><tbody>{song_rows}</tbody></table>
</body></html>"#,
        count = songs.len(),
    )
}

fn meter(song: u64, level: Option<i32>, kind: &str) -> String {
    match level {
        Some(level) => format!(
            r#"<td class="song-meter"><a href="/songs/{song}/#chart-{kind}-{level}" data-sort-key="{level}">{level}</a></td>"#
        ),
        None => r#"<td class="song-meter"></td>"#.to_owned(),
    }
}

pub fn handler(data: ItgdbData) -> impl Fn(&Asked) -> Reply + Send + Sync + 'static {
    move |asked| match asked.path.as_str() {
        "/pack_search/?q=&search_by=name&order_by=upload_date&order_dir=desc" => {
            Reply::ok(data.newest.clone())
        }
        path if path.starts_with("/pack_search/") => Reply::ok(data.search.clone()),
        path => match data.pages.iter().find(|(page, _)| page == path) {
            Some((_, body)) => Reply::ok(body.clone()),
            None => Reply::status(404),
        },
    }
}

pub async fn itgdb_site(data: ItgdbData) -> FakeSite {
    FakeSite::start_asked(handler(data)).await
}
