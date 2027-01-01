import { useState } from "react";

import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import type { Player } from "@/gen/api/grooverr/v1/player_pb";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { PlayerSelect } from "@/settings/player-select";
import { RoleSelect } from "@/settings/role-select";
import { NEW_PLAYER, type usePeopleChanges } from "@/settings/use-people";

/** Makes a user with a role and a player, in one step for the person. */
export function AddPerson({ players, add }: { players: Player[]; add: ReturnType<typeof usePeopleChanges>["add"] }) {
  const [role, setRole] = useState(Role.MEMBER);
  const [player, setPlayer] = useState(NEW_PLAYER);
  const fields = fieldErrors(add.error);
  return (
    <form
      className="grid gap-4 rounded-lg border border-dashed p-3 sm:grid-cols-2"
      onSubmit={(event) => {
        event.preventDefault();
        const form = event.currentTarget;
        const data = new FormData(form);
        const [id, displayName, password] = [textOf(data, "id"), textOf(data, "name"), textOf(data, "password")];
        add.mutate(
          { id: id.trim(), displayName: displayName.trim(), password, role, player },
          {
            onSuccess: () => {
              form.reset();
              setRole(Role.MEMBER);
              setPlayer(NEW_PLAYER);
            },
          },
        );
      }}
    >
      <Field
        label="Name to log in with"
        name="id"
        hint="Such as alice. It cannot change later."
        error={fields.id}
        autoComplete="off"
        autoCapitalize="none"
        required
      />
      <Field
        label="Name to show"
        name="name"
        hint="Such as Alice."
        error={fields["user.display_name"]}
        autoComplete="off"
      />
      <Field
        label="First password"
        name="password"
        type="password"
        hint="8 characters or more. They can change it. An agent needs none."
        error={fields["user.password"]}
        autoComplete="new-password"
      />
      <div className="grid grid-cols-2 content-start gap-2">
        <label htmlFor="role" className="grid gap-1.5 font-medium">
          Role
          <RoleSelect id="role" value={role} onChoose={setRole} />
        </label>
        <label htmlFor="player" className="grid gap-1.5 font-medium">
          Player
          <PlayerSelect id="player" players={players} value={player} onChoose={setPlayer} />
        </label>
      </div>
      {add.error && Object.keys(fields).length === 0 && (
        <div className="sm:col-span-2">
          <ErrorNotice error={add.error} />
        </div>
      )}
      {add.data?.accessError !== undefined && (
        <div className="grid gap-2 sm:col-span-2">
          <p>{add.data.user.displayName} is added, but not their role and player. Choose them in the list above.</p>
          <ErrorNotice error={add.data.accessError} />
        </div>
      )}
      <Button type="submit" variant="outline" disabled={add.isPending} className="justify-self-end sm:col-span-2">
        Add
      </Button>
    </form>
  );
}
