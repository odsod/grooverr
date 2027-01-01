import { Field, NumberField } from "@/components/field";

export default (
  <div className="grid w-80 max-w-full gap-4 rounded-lg border bg-card p-4">
    <Field label="Name" hint="To log in with, such as alice." defaultValue="alice" />
    <Field label="Password" type="password" defaultValue="short" error="It must have 8 characters or more." />
    <NumberField label="Level" min={1} value={9} onChange={() => {}} />
    <Field label="Closed" disabled defaultValue="Nobody can change this" />
  </div>
);
