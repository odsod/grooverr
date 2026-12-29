import { type ComponentProps, useId } from "react";

import { Input } from "@/components/ui/input";

type FieldProps = ComponentProps<typeof Input> & {
  label: string;
  /** What is good to know before one fills it in. */
  hint?: string;
  /** What is wrong with the value. */
  error?: string | undefined;
};

/** One value of a form, with its name and what is wrong with it. */
export function Field({ label, hint, error, ...props }: FieldProps) {
  const id = useId();
  const note = error ?? hint;
  return (
    <div className="grid gap-1.5">
      <label htmlFor={id} className="font-medium">
        {label}
      </label>
      <Input id={id} aria-invalid={error !== undefined} aria-describedby={note && `${id}-note`} {...props} />
      {note && (
        <p id={`${id}-note`} className={error ? "text-destructive" : "text-muted-foreground"}>
          {note}
        </p>
      )}
    </div>
  );
}

/** What a person wrote in a field. */
export function textOf(form: FormData, name: string): string {
  const value = form.get(name);
  if (typeof value !== "string") throw new Error(`the form has no text field ${name}`);
  return value;
}
