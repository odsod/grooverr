import { Role } from "@/gen/api/grooverr/v1/role_pb";

export const ROLE_NAMES: Record<Role, string> = {
  [Role.ROLE_UNSPECIFIED]: "No role",
  [Role.MEMBER]: "Member",
  [Role.EDITOR]: "Editor",
  [Role.ADMIN]: "Admin",
};
