import type { ComponentProps } from "react";

type SelectBoxProps = Omit<ComponentProps<"input">, "type" | "ref"> & {
  /** Some of those that it is about are selected, and some are not. */
  isSome?: boolean;
};

/** The box that selects a row, or all. */
export function SelectBox({ isSome = false, ...props }: SelectBoxProps) {
  return (
    <input
      type="checkbox"
      ref={(box) => {
        if (box) box.indeterminate = isSome;
      }}
      className="block size-5 cursor-pointer accent-primary disabled:cursor-default"
      {...props}
    />
  );
}
