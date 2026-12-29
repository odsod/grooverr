//! The end of a pack archive, and one song made from a byte range of it.

use std::{
    collections::HashSet,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    sync::Arc,
};

use grooverr_core::text::fold;
use reqwest::header::CONTENT_RANGE;
use zip::{ZipArchive, ZipWriter};

use crate::{Client, Failure, temporary_file};

const TAIL_BYTES: u64 = 1024 * 1024;
const LARGE_TAIL_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SONG_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

/// The end of a pack archive that was kept for the next song of that pack.
#[derive(Debug, Clone)]
pub(crate) struct PackEnd {
    pub(crate) pack_id: u64,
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

pub(crate) async fn fetch_pack_end(
    client: &Client,
    base: &str,
    pack_id: u64,
    cookie: Option<&str>,
) -> Result<PackEnd, Failure> {
    let path = format!("/download/pack/{pack_id}/");
    for wanted in [TAIL_BYTES, LARGE_TAIL_BYTES] {
        let range = format!("bytes=-{wanted}");
        let response = client
            .get_response(base, &path, cookie, false, Some(&range))
            .await?;
        let mut bytes = Vec::new();
        let total = read_range(response, &range, &mut bytes).await?;
        let end = PackEnd {
            pack_id,
            total,
            bytes: Arc::new(bytes),
        };
        if ZipArchive::new(PartsReader::new(&end, None)).is_ok() {
            return Ok(end);
        }
        if wanted == LARGE_TAIL_BYTES || total <= wanted {
            return Err(Failure::Changed("The pack end cannot be read.".into()));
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
        || Failure::Changed("The site sent another part of the pack than asked for.".into());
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
    while let Some(chunk) = response.chunk().await.map_err(|error| Failure::Down {
        retry_after: None,
        message: format!("The site stopped sending its part of the pack: {error}."),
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

pub(crate) async fn song_archive(
    client: &Client,
    base: &str,
    pack_id: u64,
    title: &str,
    cookie: Option<&str>,
) -> Result<File, Failure> {
    let path = format!("/download/pack/{pack_id}/");
    for attempt in 0..2 {
        let end = client.pack_end(base, pack_id, cookie).await?;
        let archive = ZipArchive::new(PartsReader::new(&end, None)).map_err(zip_failure)?;
        let directory_start = archive.central_directory_start();
        let entries = archive_entries(&archive)?;
        let folder = song_folder(&entries, title)?;
        let prefix = format!("{folder}/");
        let mut folder_entries = entries
            .iter()
            .filter(|entry| entry.name == prefix || entry.name.starts_with(&prefix));
        let first = folder_entries.next().expect("the simfile is in its folder");
        let start = folder_entries.fold(first.header_start, |start, entry| {
            start.min(entry.header_start)
        });
        let last = entries
            .iter()
            .filter(|entry| entry.name == prefix || entry.name.starts_with(&prefix))
            .map(|entry| entry.header_start)
            .max()
            .unwrap_or(first.header_start);
        let end_offset = entries
            .iter()
            .filter(|entry| entry.header_start > last)
            .map(|entry| entry.header_start)
            .min()
            .unwrap_or(directory_start);
        let length = end_offset.saturating_sub(start);
        if length > MAX_SONG_ARCHIVE_BYTES {
            return Err(not_in_archive(format!(
                "The folder of the song is larger than {} MiB.",
                MAX_SONG_ARCHIVE_BYTES / (1024 * 1024)
            )));
        }
        let range = format!("bytes={start}-{}", end_offset - 1);
        let response = match client
            .get_response(base, &path, cookie, false, Some(&range))
            .await
        {
            Ok(response) => response,
            Err(Failure::Changed(_)) if attempt == 0 => {
                client.forget_pack_end(pack_id).await;
                continue;
            }
            Err(error) => return Err(error),
        };
        let mut span = tempfile::tempfile().map_err(|error| temporary_file(&error))?;
        let total = match read_range(response, &range, &mut span).await {
            Ok(total) => total,
            Err(Failure::Changed(_)) if attempt == 0 => {
                client.forget_pack_end(pack_id).await;
                continue;
            }
            Err(error) => return Err(error),
        };
        if total != end.total {
            client.forget_pack_end(pack_id).await;
            if attempt == 0 {
                continue;
            }
            return Err(Failure::Changed("The pack changed on the site.".into()));
        }
        let reader = PartsReader::new(&end, Some((start, length, span)));
        let mut archive = ZipArchive::new(reader).map_err(zip_failure)?;
        let mut writer =
            ZipWriter::new(tempfile::tempfile().map_err(|error| temporary_file(&error))?);
        for entry in &entries {
            if entry.name.ends_with('/') || !entry.name.starts_with(&prefix) {
                continue;
            }
            let file = archive.by_index_raw(entry.index).map_err(zip_failure)?;
            writer.raw_copy_file(file).map_err(zip_failure)?;
        }
        return writer.finish().map_err(zip_failure);
    }
    Err(Failure::Changed("The pack changed on the site.".into()))
}

fn not_in_archive(message: impl Into<String>) -> Failure {
    Failure::NotInArchive(message.into())
}

fn zip_failure(error: impl std::fmt::Display) -> Failure {
    Failure::Changed(format!("The archive of the pack cannot be read: {error}."))
}

struct ArchiveEntry {
    index: usize,
    name: String,
    header_start: u64,
}

fn archive_entries(archive: &ZipArchive<PartsReader>) -> Result<Vec<ArchiveEntry>, Failure> {
    (0..archive.len())
        .map(|index| {
            let entry = archive.by_index_data(index).map_err(zip_failure)?;
            let name = entry.name().map_err(zip_failure)?;
            Ok(ArchiveEntry {
                index,
                name: name.replace('\\', "/"),
                header_start: entry.header_start(),
            })
        })
        .collect()
}

fn song_folder(entries: &[ArchiveEntry], title: &str) -> Result<String, Failure> {
    let wanted = normalized_name(title);
    if wanted.is_empty() {
        return Err(not_in_archive("The song has no title to find its folder."));
    }
    let mut folders = entries
        .iter()
        .filter(|entry| !entry.name.ends_with('/'))
        .filter_map(|entry| simfile_folder(&entry.name))
        .filter(|folder| {
            folder
                .rsplit('/')
                .next()
                .is_some_and(|name| normalized_name(name) == wanted)
        })
        .collect::<HashSet<_>>()
        .into_iter();
    match (folders.next(), folders.next()) {
        (Some(folder), None) => Ok(folder),
        (None, _) => Err(not_in_archive(format!(
            "The archive of the pack has no folder for `{title}`."
        ))),
        _ => Err(not_in_archive(format!(
            "The archive of the pack has more than one folder for `{title}`."
        ))),
    }
}

fn simfile_folder(name: &str) -> Option<String> {
    let (folder, file) = name.rsplit_once(['/', '\\'])?;
    let extension = file.rsplit_once('.')?.1;
    if !extension.eq_ignore_ascii_case("sm") && !extension.eq_ignore_ascii_case("ssc") {
        return None;
    }
    Some(folder.trim_matches(['/', '\\']).replace('\\', "/"))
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
