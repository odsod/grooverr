//! Makes an `.sm` of the `.dwi` in the folder of a song, because DeadSync does not read a `.dwi` (ADR-0044).

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use crate::song::ReadError;

/// The `.sm` that belongs in the folder of a song.
#[derive(Debug, PartialEq, Eq)]
pub struct Converted {
    /// Beside the `.dwi`, with the same name.
    pub simfile: PathBuf,
    /// Always the same for the same `.dwi` and music.
    pub content: Vec<u8>,
}

/// Reads the folder of a song, and writes nothing.
///
/// # Errors
///
/// If there is not exactly one `.dwi`, or if it cannot be converted.
pub fn convert(song: &Path) -> Result<Converted, ReadError> {
    let files = files_in(song).map_err(|source| ReadError::File {
        file: song.to_owned(),
        source,
    })?;
    let not_convertible = |file: &Path, reason: String| ReadError::Content {
        file: file.to_owned(),
        reason,
    };
    let mut dwis = files.iter().filter(|file| is_dwi(file));
    let dwi = match (dwis.next(), dwis.next()) {
        (Some(dwi), None) => dwi,
        (Some(first), Some(_)) => {
            let reason = "the folder has more than one `.dwi`, and nothing says which one counts";
            return Err(not_convertible(first, reason.to_owned()));
        }
        (None, _) => return Err(not_convertible(song, "it has no `.dwi`".to_owned())),
    };
    let bytes = fs::read(dwi).map_err(|source| ReadError::File {
        file: dwi.clone(),
        source,
    })?;
    // A simfile is text, so it can only name a file whose name is.
    let names = files.iter().filter_map(|file| file.file_name()?.to_str());
    let names = names.collect::<Vec<_>>();
    let content = grooverr_dwi::convert(&bytes, &names)
        .map_err(|error| not_convertible(dwi, error.to_string()))?;
    Ok(Converted {
        simfile: dwi.with_extension("sm"),
        content: content.into_bytes(),
    })
}

/// Not what macOS leaves beside each file, as `._song.dwi`.
pub(crate) fn is_dwi(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default();
    let extension = file.extension().and_then(OsStr::to_str);
    !name.as_encoded_bytes().starts_with(b"._")
        && extension.is_some_and(|extension| extension.eq_ignore_ascii_case("dwi"))
}

fn files_in(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = fs::read_dir(folder)?.map(|entry| Ok(entry?.path()));
    let mut files = entries.collect::<io::Result<Vec<_>>>()?;
    files.retain(|file| file.is_file());
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_dwi_is_converted_with_its_music() {
        let folder = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| fs::write(folder.path().join(name), text).unwrap();
        convert(folder.path()).unwrap_err();
        write("Song.DWI", "#BPM:120;#SINGLE:BASIC:1:8000;");
        write("._Song.dwi", "");
        write("music.mp3", "");
        let converted = convert(folder.path()).unwrap();
        assert_eq!(converted.simfile, folder.path().join("Song.sm"));
        let text = String::from_utf8(converted.content).unwrap();
        assert!(text.contains("#MUSIC:music.mp3;"), "{text}");
        write("other.dwi", "#BPM:120;#SINGLE:BASIC:1:8000;");
        let error = convert(folder.path()).unwrap_err().to_string();
        assert!(error.contains("more than one"), "{error}");
    }
}
