//! What the music of a song is, and where it starts.

use std::{
    fs::File,
    io::{self, BufReader, Read, Seek},
    path::Path,
};

use deadlib_audio_decode_mp3::{PacketReader, tags::VbrHeader};
use grooverr_proto::v1::song::AudioFormat;

/// What each decoder of MP3 adds to the silence of the encoder, in samples.
const DECODER_DELAY: u32 = 529;

/// Some MP3 files have other bytes before the music. With more of them, it is a chance that something looks like an MP3.
const MOST_JUNK: u64 = 4096;

/// What a file of music is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Audio {
    /// From the content, and not from the name.
    pub format: AudioFormat,
    /// The size of the file, without the tags before an MP3, which can have a large image.
    pub bytes: u64,
}

/// Looks at the start of a file.
///
/// # Errors
///
/// If the file cannot be read.
pub fn read_audio(music: &Path) -> io::Result<Audio> {
    let mut file = File::open(music)?;
    let mut bytes = file.metadata()?.len();
    let mut start = Vec::new();
    file.by_ref().take(512).read_to_end(&mut start)?;
    let has = |name: &[u8]| start.windows(name.len()).any(|bytes| bytes == name);
    // The streams of an Ogg file start with a small page each, which names the codec.
    let format = match start.get(..4) {
        Some(b"OggS") if has(b"\x01vorbis") => AudioFormat::OGG_VORBIS,
        Some(b"OggS") if has(b"OpusHead") => AudioFormat::OPUS,
        Some(b"OggS") if has(b"\x7fFLAC") => AudioFormat::FLAC,
        Some(b"fLaC") => AudioFormat::FLAC,
        Some(b"RIFF") if start.get(8..12) == Some(b"WAVE") => AudioFormat::WAV,
        Some(b"OggS" | b"RIFF") => AudioFormat::AUDIO_FORMAT_UNKNOWN,
        _ => {
            file.rewind()?;
            let mut packets = PacketReader::new(BufReader::new(file));
            match packets.next_packet() {
                Ok(Some(first)) if first.skipped_bytes <= MOST_JUNK => {
                    bytes = bytes.saturating_sub(first.byte_offset);
                    AudioFormat::MP3
                }
                _ => AudioFormat::AUDIO_FORMAT_UNKNOWN,
            }
        }
    };
    Ok(Audio { format, bytes })
}

/// How much silence at the start of the music a browser does not play, but DeadSync does, in seconds.
///
/// The header of an MP3 can say how much silence its encoder added. A browser leaves it out. DeadSync plays it, and one silent
/// frame for an `Info` header, because charts are timed so. Nothing if the file cannot be read.
#[must_use]
pub fn skipped_silence(music: &Path) -> Option<f64> {
    match read_audio(music).ok()?.format {
        AudioFormat::MP3 => {}
        AudioFormat::AUDIO_FORMAT_UNKNOWN => return None,
        _ => return Some(0.0),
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
        fs::write(&file, b"OggS, and then \x01vorbis").unwrap();
        assert_eq!(skipped_silence(&file), Some(0.0));
    }

    #[test]
    fn library_ac58_the_content_says_the_format() {
        let folder = tempfile::tempdir().unwrap();
        let tagged = [&b"ID3\x03\0\0\0\0\x01\0"[..], &[0; 128], &mp3(None)].concat();
        let late = [vec![0; 5000], mp3(None)].concat();
        for (content, format) in [
            (&b"OggS and \x01vorbis"[..], AudioFormat::OGG_VORBIS),
            (b"OggS and OpusHead", AudioFormat::OPUS),
            (b"OggS and \x7fFLAC", AudioFormat::FLAC),
            (b"OggS and \x80theora", AudioFormat::AUDIO_FORMAT_UNKNOWN),
            (b"fLaC", AudioFormat::FLAC),
            (b"RIFF\0\0\0\0WAVEfmt ", AudioFormat::WAV),
            (b"RIFF\0\0\0\0AVI LIST", AudioFormat::AUDIO_FORMAT_UNKNOWN),
            (&mp3(None), AudioFormat::MP3),
            (&tagged, AudioFormat::MP3),
            (&late, AudioFormat::AUDIO_FORMAT_UNKNOWN),
            (b"no music", AudioFormat::AUDIO_FORMAT_UNKNOWN),
            (b"", AudioFormat::AUDIO_FORMAT_UNKNOWN),
        ] {
            // The name says nothing.
            let file = folder.path().join("song.ogg");
            fs::write(&file, content).unwrap();
            assert_eq!(read_audio(&file).unwrap().format, format);
        }
        let file = folder.path().join("song.mp3");
        fs::write(&file, &tagged).unwrap();
        let music = u64::try_from(mp3(None).len()).unwrap();
        assert_eq!(read_audio(&file).unwrap().bytes, music);
        read_audio(&folder.path().join("gone.mp3")).unwrap_err();
    }

    #[test]
    fn deadsync_does_not_play_an_mp3_with_the_name_of_an_ogg() {
        let folder = tempfile::tempdir().unwrap();
        for (name, plays) in [("song.mp3", true), ("song.ogg", false)] {
            let file = folder.path().join(name);
            fs::write(&file, mp3(None)).unwrap();
            let length = file_length_seconds(&file, DecodeOptions::default());
            assert_eq!(length.is_ok(), plays, "{name}: {length:?}");
        }
    }
}
