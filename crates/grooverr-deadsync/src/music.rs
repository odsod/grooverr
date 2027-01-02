//! Where the music of a song starts.

use std::{fs::File, io::BufReader, path::Path};

use deadlib_audio_decode_mp3::{PacketReader, tags::VbrHeader};

/// What each decoder of MP3 adds to the silence of the encoder, in samples.
const DECODER_DELAY: u32 = 529;

/// How much silence at the start of the music a browser does not play, but DeadSync does, in seconds.
///
/// The header of an MP3 can say how much silence its encoder added. A browser leaves it out. DeadSync plays it, and one silent
/// frame for an `Info` header, because charts are timed so. Nothing if the file cannot be read.
#[must_use]
pub fn skipped_silence(music: &Path) -> Option<f64> {
    if !music.extension()?.eq_ignore_ascii_case("mp3") {
        return Some(0.0);
    }
    let mut packets = PacketReader::new(BufReader::new(File::open(music).ok()?));
    let first = packets.next_packet().ok()??;
    let Some(VbrHeader::Xing(tag)) = VbrHeader::parse(first.header, first.data).ok()? else {
        return Some(0.0);
    };
    let info = if tag.cbr_info {
        u32::try_from(first.header.samples()).ok()?
    } else {
        0
    };
    // Browsers do not know the header of GOGO, and DeadSync does not use it.
    let gapless = tag
        .gapless
        .filter(|_| tag.encoder.is_some_and(|name| !name.starts_with(b"GOGO")));
    let delay = gapless.map_or(0, |gapless| {
        u32::from(gapless.encoder_delay) + DECODER_DELAY
    });
    Some(f64::from(info + delay) / f64::from(first.header.sample_rate()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use deadlib_audio_decode::{DecodeOptions, file_length_seconds};

    use super::*;

    /// 128 kbit/s at 44.1 kHz. A frame has 1152 samples.
    const FRAME: [u8; 4] = [0xFF, 0xFB, 0x90, 0x00];
    const FRAME_BYTES: usize = 417;

    /// Silence, with a header as LAME writes it: 576 samples of delay, and as much at the end as all decoders add.
    fn mp3(header: Option<(&[u8], &[u8])>) -> Vec<u8> {
        let mut frame = FRAME.to_vec();
        frame.resize(FRAME_BYTES, 0);
        let mut file = Vec::new();
        if let Some((kind, encoder)) = header {
            let mut tag = frame.clone();
            tag[36..40].copy_from_slice(kind);
            tag[44..44 + encoder.len()].copy_from_slice(encoder);
            tag[65..68].copy_from_slice(&[0x24, 0x02, 0x11]);
            file.extend(tag);
        }
        for _ in 0..20 {
            file.extend(&frame);
        }
        file
    }

    #[test]
    fn preview_ac2_the_silence_is_what_deadsync_plays_more() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("song.MP3");
        for (header, samples) in [
            (Some((&b"Info"[..], &b"LAME3.100"[..])), 1152 + 576 + 529),
            (Some((b"Xing", b"LAME3.100")), 576 + 529),
            (Some((b"Info", b"Other")), 1152),
            (Some((b"Xing", b"GOGO")), 0),
            (None, 0),
        ] {
            fs::write(&file, mp3(header)).unwrap();
            let expected = f64::from(samples) / 44100.0;
            let found = skipped_silence(&file).unwrap();
            assert!((found - expected).abs() < 1e-9, "{header:?}: {found}");

            let game = DecodeOptions {
                mp3_gapless: false,
                mp3_info_silence: true,
            };
            let length = |options| f64::from(file_length_seconds(&file, options).unwrap());
            let more = length(game) - length(DecodeOptions::default());
            assert!(
                (found - more).abs() < 1e-4,
                "{header:?}: {found} and {more}"
            );
        }
    }

    #[test]
    fn other_music_has_none_and_a_broken_file_is_unknown() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("song.mp3");
        fs::write(&file, "no music").unwrap();
        assert_eq!(skipped_silence(&file), None);
        assert_eq!(skipped_silence(Path::new("gone.mp3")), None);
        assert_eq!(skipped_silence(Path::new("song.ogg")), Some(0.0));
    }
}
