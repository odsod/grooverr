import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { meQuery } from "@/api/client";
import { Role } from "@/gen/api/grooverr/v1/role_pb";

/** Says that no player is linked to your user, and who can change that. */
export function NoPlayer() {
  const { data: me } = useSuspenseQuery(meQuery);
  if (me.role !== Role.ADMIN) return "Your user is not linked to a player. An Admin can do that.";
  return (
    <>
      Your user is not linked to a player. Choose which one you are in{" "}
      <Link to="/settings/people" className="text-primary underline">
        People
      </Link>
      .
    </>
  );
}
