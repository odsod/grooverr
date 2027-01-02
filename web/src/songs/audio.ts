import { type Song, Song_AudioFormat as AudioFormat } from "@/gen/api/grooverr/v1/song_pb";

const FORMATS = {
  [AudioFormat.AUDIO_FORMAT_UNSPECIFIED]: "",
  [AudioFormat.AUDIO_FORMAT_UNKNOWN]: "Unknown",
  [AudioFormat.OGG_VORBIS]: "Ogg Vorbis",
  [AudioFormat.MP3]: "MP3",
  [AudioFormat.WAV]: "WAV",
  [AudioFormat.FLAC]: "FLAC",
  [AudioFormat.OPUS]: "Opus",
};

/** The format of the music. Empty for a song without music. */
export function formatText({ audioFormat }: Song): string {
  return FORMATS[audioFormat];
}

/** Such as `192 kbit/s`. Empty if nobody knows. */
export function bitrateText({ audioBitrateKbps }: Song): string {
  return audioBitrateKbps > 0 ? `${audioBitrateKbps} kbit/s` : "";
}
