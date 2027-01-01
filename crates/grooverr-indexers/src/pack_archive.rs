//! The end of a pack archive, and one song made from a byte range of it.

use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashSet},
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    sync::Arc,
};

use grooverr_core::text::fold;
use reqwest::header::CONTENT_RANGE;
use zip::{ZipArchive, ZipWriter};

use crate::{Failure, Http, SiteReader, Want, link::unsupported, temporary_file};

const TAIL_BYTES: u64 = 1024 * 1024;
const LARGE_TAIL_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SONG_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_SIMFILE_BYTES: u64 = 16 * 1024 * 1024;
/// How many folders with another name are looked into for one song.
const MAX_OTHER_FOLDERS: usize = 20;

/// The end of a pack archive that was kept for the next song of that pack.
#[derive(Debug, Clone)]
pub(crate) struct PackEnd {
    pub(crate) url: String,
    pub(crate) total: u64,
    pub(crate) bytes: Arc<Vec<u8>>,
}

struct PartsReader {
    total: u64,
    pos: u64,
    tail_start: u64,
    tail: Arc<Vec<u8>>,
    span_start: u64,
    span_len: u64,
    span: Option<File>,
}

impl PartsReader {
    fn new(end: &PackEnd, span: Option<(u64, u64, File)>) -> Self {
        let (span_start, span_len, span) = span.map_or((0, 0, None), |(s, l, f)| (s, l, Some(f)));
        Self {
            total: end.total,
            pos: 0,
            tail_start: end.total - end.bytes.len() as u64,
            tail: Arc::clone(&end.bytes),
            span_start,
            span_len,
            span,
        }
    }
}

impl Read for PartsReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.total || buf.is_empty() {
            return Ok(0);
        }
        let tail_end = self.tail_start + self.tail.len() as u64;
        if (self.tail_start..tail_end).contains(&self.pos) {
            let offset = usize::try_from(self.pos - self.tail_start).unwrap_or(usize::MAX);
            let count = buf.len().min(self.tail.len() - offset);
            buf[..count].copy_from_slice(&self.tail[offset..offset + count]);
            self.pos += count as u64;
            return Ok(count);
        }
        if let Some(span) = self.span.as_mut()
            && (self.span_start..self.span_start + self.span_len).contains(&self.pos)
        {
            span.seek(SeekFrom::Start(self.pos - self.span_start))?;
            let remaining =
                usize::try_from(self.span_start + self.span_len - self.pos).unwrap_or(usize::MAX);
            let count = buf.len().min(remaining);
            let read = span.read(&mut buf[..count])?;
            if read == 0 {
                return Err(std::io::Error::other("the fetched part ended early"));
            }
            self.pos += read as u64;
            return Ok(read);
        }
        Err(std::io::Error::other(
            "the byte is not in a fetched part of the pack",
        ))
    }
}

impl Seek for PartsReader {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let next = match pos {
            SeekFrom::Start(offset) => i128::from(offset),
            SeekFrom::End(offset) => i128::from(self.total) + i128::from(offset),
            SeekFrom::Current(offset) => i128::from(self.pos) + i128::from(offset),
        };
        let next = u64::try_from(next).map_err(|_error| std::io::Error::other("negative seek"))?;
        self.pos = next;
        Ok(next)
    }
}

pub(crate) async fn fetch_pack_end(http: &Http, url: &str) -> Result<PackEnd, Failure> {
    for wanted in [TAIL_BYTES, LARGE_TAIL_BYTES] {
        let range = format!("bytes=-{wanted}");
        let response = http.file(url, Some(&range)).await?;
        let mut bytes = Vec::new();
        let total = read_range(response, &range, &mut bytes).await?;
        let end = PackEnd {
            url: url.to_owned(),
            total,
            bytes: Arc::new(bytes),
        };
        if ZipArchive::new(PartsReader::new(&end, None)).is_ok() {
            return Ok(end);
        }
        if wanted == LARGE_TAIL_BYTES || total <= wanted {
            return Err(unsupported(format!(
                "The link on `{url}` does not give a ZIP archive."
            )));
        }
    }
    unreachable!("the last tail attempt returns")
}

fn range_bounds(range: &str, total: u64) -> Option<(u64, u64)> {
    if let Some(suffix) = range.strip_prefix("bytes=-") {
        let wanted = suffix.parse::<u64>().ok()?;
        Some((total.saturating_sub(wanted), total - 1))
    } else {
        let (start, end) = range.strip_prefix("bytes=")?.split_once('-')?;
        Some((start.parse().ok()?, end.parse().ok()?))
    }
}

async fn read_range(
    mut response: reqwest::Response,
    range: &str,
    out: &mut impl Write,
) -> Result<u64, Failure> {
    let wrong =
        || Failure::NotInArchive("The host sent another part of the pack than asked for.".into());
    let header = response
        .headers()
        .get(CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(wrong)?;
    let total = header
        .trim()
        .rsplit_once('/')
        .and_then(|(_, total)| total.parse::<u64>().ok())
        .filter(|total| *total > 0)
        .ok_or_else(wrong)?;
    let (start, end) = range_bounds(range, total).ok_or_else(wrong)?;
    if header.trim() != format!("bytes {start}-{end}/{total}") {
        return Err(wrong());
    }
    let expected = end - start + 1;
    let mut bytes = 0_u64;
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        tracing::info!(%error, "a part of a pack stopped");
        Failure::HostDown("The host stopped sending its part of the pack.".to_owned())
    })? {
        bytes += chunk.len() as u64;
        if bytes > expected {
            return Err(wrong());
        }
        out.write_all(&chunk)
            .map_err(|error| temporary_file(&error))?;
    }
    if bytes != expected {
        return Err(wrong());
    }
    out.flush().map_err(|error| temporary_file(&error))?;
    Ok(total)
}

async fn fetch_span(http: &Http, url: &str, range: &str, total: u64) -> Result<File, Failure> {
    let response = http.file(url, Some(range)).await?;
    let mut span = tempfile::tempfile().map_err(|error| temporary_file(&error))?;
    if read_range(response, range, &mut span).await? != total {
        return Err(unsupported("The pack changed on the site."));
    }
    Ok(span)
}

/// The archive of one song, made from the parts of the pack at `url` that have it.
pub(crate) async fn song_archive(
    http: &Http,
    indexer: &dyn SiteReader,
    pack_release_id: &str,
    url: &str,
    title: &str,
) -> Result<File, Failure> {
    let end = http.pack_end(url).await?;
    match find_song(http, indexer, pack_release_id, &end, title).await {
        // The pack can have another file since its end was kept.
        Err(Failure::UnsupportedLink(_)) => {
            http.forget_pack_end(url).await;
            let end = http.pack_end(url).await?;
            find_song(http, indexer, pack_release_id, &end, title).await
        }
        found => found,
    }
}

/// The title in the simfile decides. The name of the folder only says where to look first. In a folder with another name, only the simfile is
/// read, because it is small.
async fn find_song(
    http: &Http,
    indexer: &dyn SiteReader,
    pack_release_id: &str,
    end: &PackEnd,
    title: &str,
) -> Result<File, Failure> {
    let pack = Pack::read(end)?;
    let folders = pack.song_folders();
    let wanted = normalized_name(title);
    let named = folders
        .iter()
        .filter(|folder| folder_name(folder) == wanted)
        .collect::<Vec<_>>();
    if named.len() > 1 {
        return Err(not_in_archive(format!(
            "The archive of the pack has more than one folder for `{title}`."
        )));
    }
    for folder in named {
        let song = pack.fetch_folder(http, folder).await?;
        if has_title(http, &song, title)? {
            return Ok(song);
        }
    }
    let titles = indexer
        .list(Want::Pack(pack_release_id))
        .await?
        .releases
        .iter()
        .filter_map(|release| release.display_name.as_deref())
        .map(normalized_name)
        .collect::<HashSet<_>>();
    let mut others = folders
        .iter()
        .filter(|folder| folder_name(folder) != wanted)
        .collect::<Vec<_>>();
    others.sort_by_cached_key(|folder| {
        let of_another_song = titles.contains(&folder_name(folder));
        let shared = shared_letters(title, last_part(folder));
        (of_another_song, Reverse(shared), last_part(folder).len())
    });
    for folder in others.into_iter().take(MAX_OTHER_FOLDERS) {
        let simfile = pack.fetch_simfile(http, folder).await?;
        if has_title(http, &simfile, title)? {
            return pack.fetch_folder(http, folder).await;
        }
    }
    Err(not_in_archive(format!(
        "The song `{title}` was not found in the archive of the pack."
    )))
}

/// If a simfile in the archive of a song has this title.
fn has_title(http: &Http, song: &File, title: &str) -> Result<bool, Failure> {
    let mut archive = ZipArchive::new(song).map_err(zip_failure)?;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(zip_failure)?;
        let name = file.name().map_err(zip_failure)?.into_owned();
        let Some((_, extension)) = name.rsplit_once('.').filter(|_| is_simfile(&name)) else {
            continue;
        };
        let mut bytes = Vec::new();
        file.take(MAX_SIMFILE_BYTES)
            .read_to_end(&mut bytes)
            .map_err(zip_failure)?;
        let found = http.read_title(&bytes, extension);
        if found.is_some_and(|found| fold(&found) == fold(title)) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn not_in_archive(message: impl Into<String>) -> Failure {
    Failure::NotInArchive(message.into())
}

fn zip_failure(error: impl std::fmt::Display) -> Failure {
    unsupported(format!("The archive of the pack cannot be read: {error}."))
}

struct ArchiveEntry {
    index: usize,
    name: String,
    header_start: u64,
}

/// The list of files of a pack.
struct Pack<'a> {
    end: &'a PackEnd,
    entries: Vec<ArchiveEntry>,
    directory_start: u64,
}

impl<'a> Pack<'a> {
    fn read(end: &'a PackEnd) -> Result<Self, Failure> {
        let archive = ZipArchive::new(PartsReader::new(end, None)).map_err(zip_failure)?;
        Ok(Self {
            end,
            entries: archive_entries(&archive)?,
            directory_start: archive.central_directory_start(),
        })
    }

    /// The folders with simfiles.
    fn song_folders(&self) -> BTreeSet<&str> {
        self.entries
            .iter()
            .filter(|entry| is_simfile(&entry.name))
            .filter_map(|entry| Some(entry.name.rsplit_once('/')?.0))
            .collect()
    }

    /// Gets one folder from the site, as an archive of its own.
    async fn fetch_folder(&self, http: &Http, folder: &str) -> Result<File, Failure> {
        let prefix = format!("{folder}/");
        self.fetch(http, |name| name.starts_with(&prefix)).await
    }

    /// Gets the first simfile of a folder, as an archive of its own.
    async fn fetch_simfile(&self, http: &Http, folder: &str) -> Result<File, Failure> {
        let simfile = self.entries.iter().map(|entry| &entry.name).find(|name| {
            is_simfile(name) && name.rsplit_once('/').is_some_and(|(of, _)| of == folder)
        });
        self.fetch(http, |name| Some(name) == simfile.map(String::as_str))
            .await
    }

    /// Gets the part of the archive that has these files.
    async fn fetch(&self, http: &Http, wanted: impl Fn(&str) -> bool) -> Result<File, Failure> {
        let files = self.entries.iter().filter(|entry| wanted(&entry.name));
        let (start, last) = files.clone().fold((u64::MAX, 0), |(start, last), entry| {
            (start.min(entry.header_start), last.max(entry.header_start))
        });
        let end_offset = self
            .entries
            .iter()
            .map(|entry| entry.header_start)
            .filter(|header_start| *header_start > last)
            .min()
            .unwrap_or(self.directory_start);
        let length = end_offset.saturating_sub(start);
        if length > MAX_SONG_ARCHIVE_BYTES {
            return Err(not_in_archive(format!(
                "The folder of the song is larger than {} MiB.",
                MAX_SONG_ARCHIVE_BYTES / (1024 * 1024)
            )));
        }
        let range = format!("bytes={start}-{}", end_offset - 1);
        let span = fetch_span(http, &self.end.url, &range, self.end.total).await?;
        let reader = PartsReader::new(self.end, Some((start, length, span)));
        let mut archive = ZipArchive::new(reader).map_err(zip_failure)?;
        let mut writer =
            ZipWriter::new(tempfile::tempfile().map_err(|error| temporary_file(&error))?);
        for entry in files.filter(|entry| !entry.name.ends_with('/')) {
            let file = archive.by_index_raw(entry.index).map_err(zip_failure)?;
            writer.raw_copy_file(file).map_err(zip_failure)?;
        }
        writer.finish().map_err(zip_failure)
    }
}

fn archive_entries(archive: &ZipArchive<PartsReader>) -> Result<Vec<ArchiveEntry>, Failure> {
    (0..archive.len())
        .map(|index| {
            let entry = archive.by_index_data(index).map_err(zip_failure)?;
            let name = entry.name().map_err(zip_failure)?;
            Ok(ArchiveEntry {
                index,
                name: name.replace('\\', "/").trim_start_matches('/').to_owned(),
                header_start: entry.header_start(),
            })
        })
        .collect()
}

fn is_simfile(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, extension)| {
        extension.eq_ignore_ascii_case("sm") || extension.eq_ignore_ascii_case("ssc")
    })
}

/// The last part of the path of a folder, as [`normalized_name`] has it.
fn folder_name(folder: &str) -> String {
    normalized_name(last_part(folder))
}

fn last_part(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap_or(folder)
}

/// How many letters of the title are in the name of a folder, by whole words: `dp-firstcut` has 5 of `First Song`.
fn shared_letters(title: &str, folder: &str) -> usize {
    let folder = fold(folder);
    fold(title)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| folder.contains(word))
        .map(str::len)
        .sum()
}

fn normalized_name(text: &str) -> String {
    let mut depth = 0_u32;
    let kept = text
        .chars()
        .filter(|character| match character {
            '(' | '[' => {
                depth += 1;
                false
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect::<String>();
    let words = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    fold(&words)
}
