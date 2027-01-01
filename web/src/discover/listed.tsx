import type { ReactNode } from "react";

import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";

type ListedProps = {
  /** A query that gives a list in pages. */
  list: {
    error: unknown;
    data: { pages: { totalSize: number }[] } | undefined;
    hasNextPage: boolean;
    isFetchingNextPage: boolean;
    fetchNextPage: () => unknown;
  };
  /** Shows only the first few, without a way to more. */
  isShort?: boolean;
  /** What it says if there is none. */
  empty: ReactNode;
  children: ReactNode;
};

/** A list that comes in pages: that it is not there yet, why there is none, or its rows and the way to more. */
export function Listed({ list, isShort = false, empty, children }: ListedProps) {
  if (list.error) return <ErrorNotice error={list.error} />;
  if (!list.data) return <output aria-label="Loading" className="block h-28 animate-pulse border-b bg-muted" />;
  if (totalOf(list) === 0) return <div className="border-b p-3 text-muted-foreground">{empty}</div>;
  return (
    <>
      {children}
      {!isShort && list.hasNextPage && (
        <Button
          variant="ghost"
          className="w-full"
          disabled={list.isFetchingNextPage}
          onClick={() => void list.fetchNextPage()}
        >
          Show more
        </Button>
      )}
    </>
  );
}

/** Gets the next page. Not set if there is none, while it comes, or after an error. */
export function moreOf(list: Omit<ListedProps["list"], "data">): (() => void) | undefined {
  if (!list.hasNextPage || list.isFetchingNextPage || list.error) return undefined;
  return () => void list.fetchNextPage();
}

/** How many there are. Not set until it is known. */
export function totalOf({ data }: Pick<ListedProps["list"], "data">): number | undefined {
  return data?.pages.at(-1)?.totalSize;
}
