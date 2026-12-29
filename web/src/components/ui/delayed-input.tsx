import { type ComponentProps, useRef } from "react";

import { Input } from "@/components/ui/input";

const TYPING_MS = 200;

type DelayedInputProps = Omit<ComponentProps<typeof Input>, "value" | "onChange"> & {
  onChange: (value: string) => void;
};

/** An input whose change counts when the typing stops, so that not each letter is a call. */
export function DelayedInput({ onChange, ...props }: DelayedInputProps) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  return (
    <Input
      onChange={({ target }) => {
        clearTimeout(timer.current);
        timer.current = setTimeout(() => onChange(target.value), TYPING_MS);
      }}
      {...props}
    />
  );
}
