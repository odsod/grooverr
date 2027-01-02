import { type Song, Song_SimfileFormat as SimfileFormat } from "@/gen/api/grooverr/v1/song_pb";

/** The format of the simfile, as people write it: `SSC`, `SM`, `DWI` or `SMA`. */
export function simfileText({ simfileFormat }: Song): string {
  return simfileFormat === SimfileFormat.SIMFILE_FORMAT_UNSPECIFIED ? "" : SimfileFormat[simfileFormat];
}
