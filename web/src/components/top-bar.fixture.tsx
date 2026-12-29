import { create } from "@bufbuild/protobuf";

import { TopBar } from "@/components/top-bar";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { UserSchema } from "@/gen/api/grooverr/v1/user_pb";

const user = create(UserSchema, { path: "users/alice", displayName: "Alice", role: Role.EDITOR });

export default (
  <div className="self-stretch">
    <TopBar user={user} problemCount={0} onHelp={() => {}} onLogout={() => {}} />
  </div>
);
