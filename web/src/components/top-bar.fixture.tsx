import { create } from "@bufbuild/protobuf";
import { DownloadIcon, HeartPulseIcon } from "lucide-react";

import { Sign } from "@/components/sign";
import { TopBar } from "@/components/top-bar";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { UserSchema } from "@/gen/api/grooverr/v1/user_pb";

const user = create(UserSchema, { path: "users/alice", displayName: "Alice", role: Role.EDITOR });

const signs = (
  <>
    <Sign name="Downloads" icon={DownloadIcon} working={2} wrongWord="failed">
      Two are on their way.
    </Sign>
    <Sign name="Health" icon={HeartPulseIcon} wrong={1} wrongWord="to correct">
      A site has changed.
    </Sign>
  </>
);

export default (
  <div className="self-stretch">
    <TopBar user={user} signs={signs} onHelp={() => {}} onLogout={() => {}} />
  </div>
);
