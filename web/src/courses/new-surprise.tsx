import { create } from "@bufbuild/protobuf";
import { useState } from "react";

import { Field } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Select } from "@/components/select";
import { Button } from "@/components/ui/button";
import { DialogContent } from "@/components/ui/dialog";
import { type Course_Entry, Course_EntrySchema } from "@/gen/api/grooverr/v1/course_pb";
import { useLibrary } from "@/library/use-library";

/** Asks for the levels and the pack from which the game picks a song. */
export function NewSurprise({ onAdd }: { onAdd: (entry: Course_Entry) => void }) {
  const [min, setMin] = useState(8);
  const [max, setMax] = useState(8);
  const [pack, setPack] = useState("");
  const library = useLibrary();
  return (
    <DialogContent title="Add a surprise">
      <form
        className="grid gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          const rule = pack === "" ? "*" : `${pack}/*`;
          onAdd(create(Course_EntrySchema, { pick: { case: "rule", value: rule }, minLevel: min, maxLevel: max }));
        }}
      >
        <p className="text-muted-foreground">The game picks a song at random, another one each time.</p>
        <div className="grid grid-cols-2 gap-4">
          <Field
            label="From level"
            name="min"
            type="number"
            min={1}
            value={min}
            onChange={({ target }) => {
              const next = target.valueAsNumber || 1;
              setMin(next);
              setMax(Math.max(next, max));
            }}
          />
          <Field
            label="To level"
            name="max"
            type="number"
            min={min}
            value={max}
            onChange={({ target }) => setMax(target.valueAsNumber || min)}
          />
        </div>
        <label className="grid gap-1.5">
          From
          <Select value={pack} onChange={({ target }) => setPack(target.value)}>
            <option value="">All packs</option>
            {library.data?.map(({ path, name, packs }) => (
              <optgroup key={path} label={name}>
                {packs.map(({ path: each, displayName, folderName }) => (
                  // The game knows a pack by its folder.
                  <option key={each} value={folderName}>
                    {displayName}
                  </option>
                ))}
              </optgroup>
            ))}
          </Select>
        </label>
        {library.error && <ErrorNotice error={library.error} />}
        <Button type="submit" className="justify-self-end">
          Add
        </Button>
      </form>
    </DialogContent>
  );
}
