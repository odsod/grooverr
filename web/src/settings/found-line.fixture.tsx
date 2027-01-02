import { create } from "@bufbuild/protobuf";

import { Button } from "@/components/ui/button";
import { Game_Type, GameSchema } from "@/gen/api/grooverr/v1/game_pb";
import { Problem_Reason } from "@/gen/api/grooverr/v1/problem_pb";
import { SongFolderSchema } from "@/gen/api/grooverr/v1/song_folder_pb";
import { foundGame, foundSongFolder } from "@/settings/found";
import { FoundLine } from "@/settings/found-line";

const game = create(GameSchema, {
  type: Game_Type.DEADSYNC,
  displayName: "DeadSync",
  directory: "/data/deadsync",
  profileCount: 2,
  writable: true,
});
const songs = create(SongFolderSchema, {
  displayName: "deadsync songs",
  directory: "/data/deadsync/songs",
  packCount: 41,
});
const closed = create(SongFolderSchema, {
  displayName: "old songs",
  directory: "/data/old/songs",
  packCount: 1,
  problems: [{ reason: Problem_Reason.NOT_WRITABLE, message: "Grooverr may only read `/data/old/songs`." }],
});

export default (
  <div className="w-120 max-w-full divide-y rounded-lg border bg-card text-card-foreground">
    <FoundLine found={foundGame(game)} choice={<input type="checkbox" defaultChecked className="mt-1 size-4" />} />
    <FoundLine found={foundSongFolder(songs)} action={<Button variant="outline">Add</Button>} />
    <FoundLine found={foundSongFolder(closed)} action={<Button variant="outline">Add</Button>} />
  </div>
);
