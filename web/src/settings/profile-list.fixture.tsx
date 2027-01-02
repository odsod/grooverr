import { create } from "@bufbuild/protobuf";

import { GameProfileSchema } from "@/gen/api/grooverr/v1/game_profile_pb";
import { PlayerSchema } from "@/gen/api/grooverr/v1/player_pb";
import { ProfileList } from "@/settings/profile-list";

const [ann, other] = ["players/a", "players/b"];
const profile = (path: string, game: string, player: string, playCount: number) =>
  create(GameProfileSchema, { path, game, player, playCount, displayName: "Ann", initials: "ANN" });

export default (
  <div className="w-160 max-w-full">
    <ProfileList
      profiles={[
        profile("games/one/profiles/a", "games/one", ann, 812),
        profile("games/two/profiles/a", "games/two", ann, 3),
        profile("games/three/profiles/b", "games/three", other, 41),
      ]}
      players={[ann, other].map((path) => create(PlayerSchema, { path, displayName: "Ann" }))}
      gameName={(path) => ({ "games/one": "DeadSync", "games/two": "Dev" })[path] ?? "ITGmania"}
      disabled={false}
      onChoose={() => {}}
    />
  </div>
);
