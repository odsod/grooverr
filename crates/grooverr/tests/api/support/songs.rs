//! Songs for tests, all made here.

use std::{fs, path::Path};

/// A song that a test writes to a library.
pub struct TestSong {
    pub title: &'static str,
    pub artist: &'static str,
    /// The steps type, the difficulty, the level and the arrows of one measure.
    pub charts: Vec<(&'static str, &'static str, u32, &'static str)>,
}

impl TestSong {
    pub fn new(title: &'static str) -> Self {
        Self {
            title,
            artist: "Tester",
            charts: vec![("dance-single", "Hard", 7, "1000\n0100\n0010\n0001")],
        }
    }

    /// The song with another artist.
    pub fn with_artist(mut self, artist: &'static str) -> Self {
        self.artist = artist;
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
        let folder = pack.join(self.title);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("song.sm"), self.simfile()).unwrap();
        fs::write(folder.join("song.wav"), silence()).unwrap();
    }

    fn simfile(&self) -> String {
        let header = format!(
            "#TITLE:{};\n#ARTIST:{};\n#MUSIC:song.wav;\n#OFFSET:0.009;\n#BPMS:0=120;\n#STOPS:;\n",
            self.title, self.artist
        );
        let charts = self.charts.iter().map(|(steps_type, difficulty, level, arrows)| {
            format!("#NOTES:\n{steps_type}:\ntester:\n{difficulty}:\n{level}:\n0,0,0,0,0:\n{arrows}\n;\n")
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
