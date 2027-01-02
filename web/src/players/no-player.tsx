import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { meQuery } from "@/api/client";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { useGameProfiles } from "@/settings/use-games";

/** Says why your user has no player, and who can change that. */
export function NoPlayer() {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: profiles } = useGameProfiles();
  if (profiles.length === 0)
    return (
      <>
        There are no players, because they come from a game. Grooverr reads DeadSync, ITGmania, StepMania 5 and Project
        OutFox.{" "}
        {me.role === Role.ADMIN ? (
          <Link to="/settings/library" className="text-primary underline">
            Add a game.
          </Link>
        ) : (
          "An Admin can add one."
        )}
      </>
    );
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
