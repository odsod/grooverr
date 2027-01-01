import {
  type CellData,
  columnOrderingFeature,
  columnVisibilityFeature,
  type RowData,
  rowSortingFeature,
  type TableFeatures,
  tableFeatures,
} from "@tanstack/react-table";
import type { ReactNode } from "react";

/** What our tables use of TanStack Table. The server sorts and filters, so there is no row model for it (ADR-0047). */
export const features = tableFeatures({ columnOrderingFeature, columnVisibilityFeature, rowSortingFeature });
export type Features = typeof features;

declare module "@tanstack/react-table" {
  /** What a column says that TanStack Table does not know. A column that always shows has `enableHiding: false`. */
  interface ColumnMeta<
    in out TFeatures extends TableFeatures,
    in out TData extends RowData,
    TValue extends CellData = CellData,
  > {
    /** In rem. That of the name is its least width. */
    width: number;
    align?: "right";
    /** What the name of the column means, as its title. */
    title?: string;
    /** A button beside the name of the column, that explains it. */
    hint?: ReactNode;
    /** It shows only if a person wants it. */
    isExtra?: true;
    /** The column that takes the room that is left, and the press on the row. */
    isName?: true;
    /** A few words for the line below the name, if the column has no room. Those of the name always show. Empty if nobody knows. */
    words?: (row: TData) => string;
    /** More below the name, such as links: of the name always, and of another column if it has no room. */
    below?: (row: TData) => ReactNode;
  }
}
