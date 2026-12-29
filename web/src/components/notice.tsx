import { cn } from "cn";
import type { ReactNode } from "react";

import { describeError } from "@/api/errors";

type NoticeProps = {
  title: string;
  children?: ReactNode;
  /** What a person can do about it, such as a button. */
  action?: ReactNode;
  tone?: "plain" | "error";
  className?: string;
};

/** Says something in place of data: that there is none, or what went wrong. */
export function Notice({ title, children, action, tone = "plain", className }: NoticeProps) {
  return (
    <div
      role={tone === "error" ? "alert" : "status"}
      className={cn(
        "grid justify-items-start gap-2 rounded-lg border bg-card p-4 text-card-foreground",
        tone === "error" && "border-destructive",
        className,
      )}
    >
      <p className={cn("font-display text-base", tone === "error" && "text-destructive")}>{title}</p>
      {children && <div className="wrap-anywhere text-muted-foreground">{children}</div>}
      {action}
    </div>
  );
}

type ErrorNoticeProps = Pick<NoticeProps, "action" | "className"> & { error: unknown };

/** An error of the API, in words for a person. */
export function ErrorNotice({ error, ...rest }: ErrorNoticeProps) {
  const { title, detail } = describeError(error);
  return (
    <Notice tone="error" title={title} {...rest}>
      {detail}
    </Notice>
  );
}
