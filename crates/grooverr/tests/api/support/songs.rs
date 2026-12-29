//! Songs for tests, all made here.

use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// A song that a test writes to a library.
pub struct TestSong {
    pub title: &'static str,
    pub artist: &'static str,
    pub translit_title: &'static str,
    /// The description of the steps, where a simfile names who made them.
    pub step_artist: &'static str,
    /// The steps type, the difficulty, the level and the arrows of one measure.
    pub charts: Vec<(&'static str, &'static str, u32, &'static str)>,
}

impl TestSong {
    pub fn new(title: &'static str) -> Self {
        Self {
            title,
            artist: "Tester",
            translit_title: "",
            step_artist: "tester",
            charts: vec![("dance-single", "Hard", 7, "1000\n0100\n0010\n0001")],
        }
    }

    /// The song with another artist.
    pub fn with_artist(mut self, artist: &'static str) -> Self {
        self.artist = artist;
        self
    }

    /// The song with another step artist.
    pub fn with_step_artist(mut self, step_artist: &'static str) -> Self {
        self.step_artist = step_artist;
        self
    }

    /// The song with a transliterated title.
    pub fn with_translit_title(mut self, title: &'static str) -> Self {
        self.translit_title = title;
        self
    }

    /// The song with these charts, in place of the default one.
    pub fn with_charts(
        mut self,
        charts: Vec<(&'static str, &'static str, u32, &'static str)>,
    ) -> Self {
        self.charts = charts;
        self
    }

    /// Writes the simfile and a second of silence.
    pub fn write(&self, pack: &Path) {
        self.write_in(pack, self.title);
    }

    /// Writes the song in a folder of another name.
    pub fn write_in(&self, pack: &Path, folder_name: &str) {
        let folder = pack.join(folder_name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("song.sm"), self.simfile()).unwrap();
        fs::write(folder.join("song.wav"), silence()).unwrap();
    }

    fn simfile(&self) -> String {
        let mut header = format!(
            "#TITLE:{};\n#ARTIST:{};\n#MUSIC:song.wav;\n#OFFSET:0.009;\n#BPMS:0=120;\n#STOPS:;\n",
            self.title, self.artist
        );
        if !self.translit_title.is_empty() {
            header = header.replace(
                "\n#ARTIST:",
                &format!("\n#TITLETRANSLIT:{};\n#ARTIST:", self.translit_title),
            );
        }
        let step_artist = self.step_artist;
        let charts = self.charts.iter().map(|(steps_type, difficulty, level, arrows)| {
            format!("#NOTES:\n{steps_type}:\n{step_artist}:\n{difficulty}:\n{level}:\n0,0,0,0,0:\n{arrows}\n;\n")
        });
        header + &charts.collect::<String>()
    }
}

/// A second of silence as WAV: 8000 samples of 16 bits, one channel.
fn silence() -> Vec<u8> {
    const RATE: u32 = 8000;
    let size = RATE * 2;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend(size.to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    wav.resize(wav.len() + size as usize, 0);
    wav
}

pub fn zip_with(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(name, options).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

pub fn zip_tree(root: &Path) -> Vec<u8> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                files.push((name, fs::read(&path).unwrap()));
            }
        }
    }
    zip_with(&files)
}

pub fn song_zip(pack: &str, songs: &[&'static str]) -> Vec<u8> {
    let tmp = tempfile::tempdir().unwrap();
    for song in songs {
        TestSong::new(song).write(&tmp.path().join(pack));
    }
    zip_tree(tmp.path())
}

pub fn bare_zip(song: &'static str) -> Vec<u8> {
    let tmp = tempfile::tempdir().unwrap();
    TestSong::new(song).write(tmp.path());
    zip_tree(tmp.path())
}
