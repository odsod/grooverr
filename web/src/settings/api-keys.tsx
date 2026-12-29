import { timestampDate } from "@bufbuild/protobuf/wkt";
import { useSuspenseQuery } from "@tanstack/react-query";
import { cn } from "cn";
import { useState } from "react";

import { meQuery } from "@/api/client";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { ROLE_NAMES } from "@/components/role-names";
import { Select } from "@/components/select";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import type { ApiKey } from "@/gen/api/grooverr/v1/api_key_pb";
import { Role } from "@/gen/api/grooverr/v1/role_pb";
import { BOX, Section } from "@/settings/section";
import { useApiKeys } from "@/settings/use-account";

/** The keys for agents and programs: make one, see it once, and take one away. */
export function ApiKeys() {
  const { keys, add, remove } = useApiKeys();
  const [leaving, setLeaving] = useState<ApiKey>();
  const error = keys.error ?? remove.error;
  return (
    <Section title="Keys for agents" note="With a key, an agent or a program uses Grooverr as you. Make one for each.">
      {error && <ErrorNotice error={error} />}
      {keys.isPending && <Loading />}
      {keys.data && keys.data.length > 0 && (
        <ul aria-label="Keys" className={cn(BOX, "divide-y")}>
          {keys.data.map((key) => (
            <li key={key.path} className="flex min-h-14 items-center gap-3 px-3">
              <div className="min-w-0 flex-1">
                <p className="truncate font-medium">{key.displayName}</p>
                <p className="text-xs text-muted-foreground tabular-nums">
                  {ROLE_NAMES[key.role]} ·{" "}
                  {key.lastUseTime
                    ? `last used ${timestampDate(key.lastUseTime).toLocaleDateString("sv")}`
                    : "never used"}
                </p>
              </div>
              <Button variant="outline" aria-label={`Delete ${key.displayName}`} onClick={() => setLeaving(key)}>
                Delete
              </Button>
            </li>
          ))}
        </ul>
      )}
      {add.data ? <NewKey secret={add.data.secretValue} onDone={() => add.reset()} /> : <AddKey add={add} />}
      <Dialog open={leaving !== undefined} onOpenChange={() => setLeaving(undefined)}>
        <DialogContent title="Delete the key?">
          <p>{leaving?.displayName} stops working at once. A deleted key cannot come back.</p>
          <div className="flex justify-end gap-2">
            <Button variant="outline" onClick={() => setLeaving(undefined)}>
              Keep it
            </Button>
            <Button
              onClick={() => {
                if (leaving) remove.mutate(leaving.path);
                setLeaving(undefined);
              }}
            >
              Delete
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </Section>
  );
}

function AddKey({ add }: { add: ReturnType<typeof useApiKeys>["add"] }) {
  const { data: me } = useSuspenseQuery(meQuery);
  // A key never can do more than its user.
  const roles = [Role.MEMBER, Role.EDITOR, Role.ADMIN].filter((role) => role <= me.role);
  const [role, setRole] = useState(Role.MEMBER);
  return (
    <form
      className="grid gap-3 rounded-lg border border-dashed p-3"
      onSubmit={(event) => {
        event.preventDefault();
        const displayName = textOf(new FormData(event.currentTarget), "name").trim();
        add.mutate({ displayName, role });
      }}
    >
      <div className="flex flex-wrap items-end gap-3">
        <div className="min-w-48 flex-1">
          <Field label="What uses it" name="name" placeholder="Laptop agent" autoComplete="off" required />
        </div>
        <label className="grid gap-1.5 font-medium">
          What it can do
          <Select
            value={role}
            onChange={({ target }) => setRole(roles.find((each) => String(each) === target.value) ?? Role.MEMBER)}
          >
            {roles.map((each) => (
              <option key={each} value={each}>
                {ROLE_NAMES[each]}
              </option>
            ))}
          </Select>
        </label>
        <Button type="submit" variant="outline" disabled={add.isPending}>
          Make a key
        </Button>
      </div>
      {add.error && <ErrorNotice error={add.error} />}
    </form>
  );
}

/** The two values that an agent needs. Only here, because the server keeps only a hash of the key. */
function NewKey({ secret, onDone }: { secret: string; onDone: () => void }) {
  const [isCopied, setIsCopied] = useState(false);
  const text = `export GROOVERR_URL=${window.location.origin}\nexport GROOVERR_API_KEY=${secret}`;
  // A browser gives this only to a page with HTTPS. Without it, a person copies the text.
  const canCopy = window.isSecureContext;
  return (
    <div className={cn(BOX, "grid gap-3 border-primary p-3")}>
      <p>Copy the key now. Grooverr does not show it again.</p>
      <textarea
        aria-label="The new key"
        readOnly
        rows={2}
        value={text}
        onFocus={({ target }) => target.select()}
        className="w-full resize-none rounded-md border border-input bg-muted p-2 font-mono text-xs break-all outline-none focus-visible:ring-2 focus-visible:ring-ring"
      />
      <div className="flex justify-end gap-2">
        {canCopy && (
          <Button
            variant="outline"
            onClick={() => void navigator.clipboard.writeText(text).then(() => setIsCopied(true))}
          >
            {isCopied ? "Copied" : "Copy"}
          </Button>
        )}
        <Button onClick={onDone}>Done</Button>
      </div>
    </div>
  );
}
