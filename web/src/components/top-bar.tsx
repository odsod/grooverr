import { Link } from "@tanstack/react-router";
import {
  FolderIcon,
  GlobeIcon,
  HeartPulseIcon,
  HistoryIcon,
  KeyboardIcon,
  LogOutIcon,
  RefreshCwIcon,
  UserIcon,
  UsersIcon,
} from "lucide-react";
import { type ReactNode, useState } from "react";

import { Logo } from "@/components/logo";
import { PlaceTabs } from "@/components/places";
import { ROLE_NAMES } from "@/components/role-names";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { UserAvatar } from "@/components/user-badge";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import type { User } from "@/gen/api/grooverr/v1/user_pb";
import { type Mode, MODES, savedMode, setMode } from "@/mode";

const MODE_NAMES: Record<Mode, string> = { system: "As the system", light: "Light", dark: "Dark" };

type TopBarProps = {
  user: User;
  /** What goes on in all of Grooverr, beside the user (ADR-0049). */
  signs: ReactNode;
  onHelp: () => void;
  onLogout: () => void;
};

/** The top of each page: the logo, and what belongs to the person. */
export function TopBar({ user, signs, onHelp, onLogout }: TopBarProps) {
  const [mode, changeMode] = useState(savedMode);
  const change = (value: string) => {
    const next = MODES.find((known) => known === value) ?? "system";
    setMode(next);
    changeMode(next);
  };
  return (
    <header className="flex h-11 shrink-0 items-center justify-between border-b border-primary bg-card px-3 shadow-glow md:px-4">
      <div className="flex h-full items-center gap-6">
        <Link
          to="/"
          aria-label="Grooverr, start page"
          className="rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <Logo variant="small" className="h-8" />
        </Link>
        <PlaceTabs />
      </div>
      <div className="flex items-center gap-1">
        {signs}
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="ghost" className="text-muted-foreground">
              <UserAvatar user={user.path} displayName={user.displayName} />
              <span className="sr-only sm:not-sr-only">{user.displayName}</span>
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuLabel>{ROLE_NAMES[user.role]}</DropdownMenuLabel>
            <DropdownMenuSeparator />
            <DropdownMenuRadioGroup value={mode} onValueChange={change}>
              {MODES.map((choice) => (
                <DropdownMenuRadioItem key={choice} value={choice}>
                  {MODE_NAMES[choice]}
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
            <DropdownMenuSeparator />
            <DropdownMenuItem asChild>
              <Link to="/settings/account">
                <UserIcon />
                Account
              </Link>
            </DropdownMenuItem>
            <DropdownMenuItem asChild>
              <Link to="/settings/library">
                <FolderIcon />
                Games and songs
              </Link>
            </DropdownMenuItem>
            <DropdownMenuItem asChild>
              <Link to="/settings/sites">
                <GlobeIcon />
                Sites
              </Link>
            </DropdownMenuItem>
            {user.role === Role.ADMIN && (
              <DropdownMenuItem asChild>
                <Link to="/settings/people">
                  <UsersIcon />
                  People
                </Link>
              </DropdownMenuItem>
            )}
            <DropdownMenuItem asChild>
              <Link to="/settings/activity">
                <HistoryIcon />
                Activity
              </Link>
            </DropdownMenuItem>
            <DropdownMenuItem asChild>
              <Link to="/settings/jobs">
                <RefreshCwIcon />
                Background work
              </Link>
            </DropdownMenuItem>
            <DropdownMenuItem asChild>
              <Link to="/settings/health">
                <HeartPulseIcon />
                Health
              </Link>
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={onHelp}>
              <KeyboardIcon />
              Shortcuts
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={onLogout}>
              <LogOutIcon />
              Log out
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    </header>
  );
}
