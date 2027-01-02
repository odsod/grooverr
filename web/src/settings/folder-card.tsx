import { EllipsisIcon } from "lucide-react";
import { type ReactNode, useState } from "react";

import { ErrorNotice } from "@/components/notice";
import { Problems } from "@/components/problems";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { Problem } from "@/gen/api/grooverr/v1/problem_pb";

/** What an Admin can do with one. */
export type FolderActions = {
  /** Not set for the first one. */
  onMoveUp: (() => void) | undefined;
  onRemove: () => void;
  /** The form to change it. It says when it is done. */
  renderForm: (onDone: () => void) => ReactNode;
  isBusy: boolean;
  error: unknown;
};

type FolderCardProps = {
  icon: ReactNode;
  name: string;
  directory: string;
  /** Such as how much is in it. */
  facts: ReactNode;
  problems: Problem[];
  /** Not set for who cannot change it. */
  actions: FolderActions | undefined;
  /** What goes away with it. */
  question: string;
  /** A button beside the menu. */
  button?: ReactNode;
  children?: ReactNode;
};

/** A game or a song folder in the settings: what it is, what is wrong, and a menu to change it. */
export function FolderCard(props: FolderCardProps) {
  const { icon, name, directory, facts, problems, actions, question, button, children } = props;
  const [dialog, setDialog] = useState<"edit" | "remove">();
  const close = () => setDialog(undefined);
  return (
    <section aria-label={name} className="grid gap-2 rounded-lg border bg-card p-3 text-card-foreground">
      <div className="flex items-start gap-3">
        <span className="mt-0.5 shrink-0 text-muted-foreground *:size-5">{icon}</span>
        <div className="min-w-0 flex-1">
          <h3 className="font-medium wrap-anywhere">{name}</h3>
          <p className="text-xs wrap-anywhere text-muted-foreground">{directory}</p>
          <p className="text-muted-foreground tabular-nums">{facts}</p>
        </div>
        {button}
        {actions && (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon" aria-label={`More for ${name}`} disabled={actions.isBusy}>
                <EllipsisIcon />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onSelect={() => setDialog("edit")}>Edit…</DropdownMenuItem>
              {actions.onMoveUp && <DropdownMenuItem onSelect={actions.onMoveUp}>Move up</DropdownMenuItem>}
              <DropdownMenuItem onSelect={() => setDialog("remove")}>Take away…</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      </div>
      <Problems problems={problems} />
      {children}
      {Boolean(actions?.error) && <ErrorNotice error={actions?.error} />}
      <Dialog open={dialog === "edit"} onOpenChange={close}>
        <DialogContent title={`Edit ${name}`}>{actions?.renderForm(close)}</DialogContent>
      </Dialog>
      <Dialog open={dialog === "remove"} onOpenChange={close}>
        <DialogContent title={`Take ${name} away?`}>
          <p>{question} No file is changed or deleted, and you can add it again.</p>
          <div className="flex justify-end gap-2">
            <Button variant="outline" onClick={close}>
              Keep it
            </Button>
            <Button
              onClick={() => {
                actions?.onRemove();
                close();
              }}
            >
              Take it away
            </Button>
          </div>
        </DialogContent>
      </Dialog>
    </section>
  );
}
