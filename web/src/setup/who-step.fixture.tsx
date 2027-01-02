import { create } from "@bufbuild/protobuf";

import { GameProfileSchema } from "@/gen/api/grooverr/v1/game_profile_pb";
import { WhoStep } from "@/setup/who-step";

const profiles = ["Ann", "Bob"].map((displayName, index) =>
  create(GameProfileSchema, { player: `players/${displayName}`, displayName, playCount: 812 * index }),
);

export default (
  <WhoStep profiles={profiles} gameName={() => undefined} onChoose={() => {}} isBusy={false} error={null} />
);
