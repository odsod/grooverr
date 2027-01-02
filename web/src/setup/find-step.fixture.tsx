import { create } from "@bufbuild/protobuf";

import { Game_Type, GameSchema } from "@/gen/api/grooverr/v1/game_pb";
import { Problem_Reason, ProblemSchema } from "@/gen/api/grooverr/v1/problem_pb";
import { SongFolderSchema } from "@/gen/api/grooverr/v1/song_folder_pb";
import type { Detected } from "@/settings/use-detected";
import { FindStep } from "@/setup/find-step";

const nothing: Detected = { games: [], songFolders: [], problems: [], others: [], dataDirectories: ["/data"] };
const found: Detected = {
  ...nothing,
  games: [
    create(GameSchema, {
      type: Game_Type.DEADSYNC,
      displayName: "DeadSync",
      directory: "/data/deadsync",
      profileCount: 2,
    }),
  ],
  songFolders: [
    create(SongFolderSchema, {
      displayName: "deadsync songs",
      directory: "/data/deadsync/songs",
      packCount: 41,
      writable: true,
    }),
  ],
};
const notKept = create(ProblemSchema, {
  reason: Problem_Reason.STORAGE_NOT_KEPT,
  message: "All in `/data` is lost with the container.",
});

const show = (detected: Detected) => (
  <FindStep detected={detected} onUse={() => {}} onLookAgain={() => {}} isBusy={false} error={null} />
);

export default {
  found: show(found),
  empty: show(nothing),
  "something else": show({ ...nothing, others: ["/data/music", "/data/photos"] }),
  "not kept": show({ ...nothing, problems: [notKept] }),
};
