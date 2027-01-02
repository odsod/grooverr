import { EllipsisIcon } from "lucide-react";
import { useState } from "react";

import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { UserAvatar } from "@/components/user-badge";
import type { Player } from "@/gen/api/grooverr/v1/player_pb";
import type { User } from "@/gen/api/grooverr/v1/user_pb";
import { SiteLinks } from "@/players/site-links";
import { PlayerSelect } from "@/settings/player-select";
import { RoleSelect } from "@/settings/role-select";
import type { usePeopleChanges } from "@/settings/use-people";

type PersonLineProps = {
  user: User;
  players: Player[];
  /** The Admin who looks. They cannot take their own rights away by mistake. */
  isMe: boolean;
  changes: ReturnType<typeof usePeopleChanges>;
};

/** One who uses Grooverr: what they can do, and who they are in the game. */
export function PersonLine({ user, players, isMe, changes }: PersonLineProps) {
  const { path, displayName, role, player, problems } = user;
  const [dialog, setDialog] = useState<"password" | "sites" | "delete">();
  const { setRole, setPlayer, setPassword } = changes;
  // The choice shows at once, and nobody changes it again before it is saved.
  const newRole = setRole.isPending && setRole.variables.path === path ? setRole.variables.role : role;
  const newPlayer = setPlayer.isPending && setPlayer.variables.user.path === path ? setPlayer.variables.player : player;
  const close = () => {
    setDialog(undefined);
    // Else the next person would show what was wrong with this one.
    setPassword.reset();
  };
  return (
    <li className="grid gap-2 p-3">
      <div className="flex flex-wrap items-center gap-2">
        <UserAvatar user={path} displayName={displayName} />
        <div className="min-w-32 flex-1">
          <p className="truncate font-medium">{displayName}</p>
          <p className="truncate text-xs text-muted-foreground">
            {path.replace("users/", "")}
            {isMe && " · you"}
          </p>
        </div>
        <div className="order-last grid w-full grid-cols-2 gap-2 sm:order-none sm:w-80">
          <RoleSelect
            label={`Role of ${displayName}`}
            value={newRole}
            disabled={isMe || setRole.isPending}
            onChoose={(next) => setRole.mutate({ path, role: next })}
          />
          <PlayerSelect
            label={`Player of ${displayName}`}
            players={players}
            value={newPlayer}
            disabled={setPlayer.isPending}
            onChoose={(next) => setPlayer.mutate({ user, player: next })}
          />
        </div>
        {isMe ? (
          // Theirs are on the account page.
          <span className="hidden size-9 sm:block" />
        ) : (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon" aria-label={`More for ${displayName}`}>
                <EllipsisIcon />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onSelect={() => setDialog("password")}>New password</DropdownMenuItem>
              {player !== "" && <DropdownMenuItem onSelect={() => setDialog("sites")}>On other sites</DropdownMenuItem>}
              <DropdownMenuItem onSelect={() => setDialog("delete")}>Delete</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      </div>
      {problems.map(({ message }) => (
        <p key={message} role="alert" className="wrap-anywhere text-destructive">
          {message}
        </p>
      ))}
      <Dialog open={dialog !== undefined} onOpenChange={close}>
        {dialog === "password" && <NewPassword user={user} setPassword={setPassword} onDone={close} />}
        {dialog === "sites" && (
          <DialogContent title={`${displayName} on other sites`}>
            <p className="text-muted-foreground">The plays that the site has show in their scores.</p>
            <SiteLinks player={player} />
          </DialogContent>
        )}
        {dialog === "delete" && (
          <DialogContent title={`Delete ${displayName}?`}>
            <p>
              They cannot log in any more, and their keys stop working. Their player stays, with all lists and scores.
            </p>
            <div className="flex justify-end gap-2">
              <Button variant="outline" onClick={close}>
                Keep them
              </Button>
              <Button
                onClick={() => {
                  changes.remove.mutate(path);
                  close();
                }}
              >
                Delete
              </Button>
            </div>
          </DialogContent>
        )}
      </Dialog>
    </li>
  );
}

type NewPasswordProps = Pick<PersonLineProps, "user"> & {
  setPassword: PersonLineProps["changes"]["setPassword"];
  onDone: () => void;
};

function NewPassword({ user: { path, displayName }, setPassword, onDone }: NewPasswordProps) {
  const problem = fieldErrors(setPassword.error)["user.password"];
  return (
    <DialogContent title={`New password for ${displayName}`}>
      <form
        className="grid gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          const password = textOf(new FormData(event.currentTarget), "password");
          setPassword.mutate({ path, password }, { onSuccess: onDone });
        }}
      >
        <p className="text-muted-foreground">It logs them out everywhere. They can change it on their account page.</p>
        <Field
          label="Password"
          name="password"
          type="password"
          hint="8 characters or more."
          error={problem}
          autoComplete="new-password"
          required
        />
        {setPassword.error && problem === undefined && <ErrorNotice error={setPassword.error} />}
        <Button type="submit" disabled={setPassword.isPending} className="justify-self-end">
          Save
        </Button>
      </form>
    </DialogContent>
  );
}
