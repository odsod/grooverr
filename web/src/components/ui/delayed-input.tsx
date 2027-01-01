import { type ComponentProps, useEffect, useRef } from "react";

import { Input } from "@/components/ui/input";

const TYPING_MS = 200;

type DelayedInputProps = Omit<ComponentProps<typeof Input>, "value" | "onChange" | "onBlur"> & {
  onChange: (value: string) => void;
};

/** An input whose change counts when the typing stops or the focus leaves, so that not each letter is a call. */
export function DelayedInput({ onChange, ...props }: DelayedInputProps) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const stop = () => {
    clearTimeout(timer.current);
    timer.current = undefined;
  };
  // A change after the page is left would lead back to it.
  useEffect(() => () => clearTimeout(timer.current), []);
  return (
    <Input
      onChange={({ target }) => {
        stop();
        timer.current = setTimeout(() => {
          timer.current = undefined;
          onChange(target.value);
        }, TYPING_MS);
      }}
      onBlur={({ target }) => {
        if (timer.current === undefined) return;
        stop();
        onChange(target.value);
      }}
      {...props}
    />
  );
}
