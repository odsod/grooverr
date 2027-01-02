import { UserBadge } from "@/components/user-badge";

export default (
  <div className="grid w-40 gap-2 rounded-lg border bg-card p-3 text-card-foreground">
    <UserBadge user="users/alice" displayName="Alice" />
    <UserBadge user="users/bob" displayName="bob" />
    <UserBadge user="users/kite" displayName="The agent of the whole arcade" />
    <UserBadge user="" displayName="Somebody" />
  </div>
);
