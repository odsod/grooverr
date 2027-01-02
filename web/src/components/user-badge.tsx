import { cn } from "cn";

import { groundOf } from "@/components/picture-ground";

type UserBadgeProps = {
  /** The path, such as `users/alice`. Empty if the user is gone. */
  user: string;
  displayName: string;
  className?: string;
};

/** Who did or owns something. The same wherever the page names a user (ADR-0033). */
export function UserBadge({ user, displayName, className }: UserBadgeProps) {
  return (
    <span className={cn("inline-flex max-w-full min-w-0 items-center gap-1.5 align-bottom", className)}>
      <UserAvatar user={user} displayName={displayName} />
      <span className="truncate">{displayName}</span>
    </span>
  );
}

/** Only the avatar, for a place that has the name beside it in another way. */
export function UserAvatar({ user, displayName }: Omit<UserBadgeProps, "className">) {
  return (
    <span
      aria-hidden
      className={cn(
        "grid size-5 shrink-0 place-items-center rounded-full font-display text-xs text-foreground uppercase",
        // By the path and not the name, which a person can change.
        user === "" ? "bg-muted" : groundOf(user),
      )}
    >
      {displayName.slice(0, 1)}
    </span>
  );
}
