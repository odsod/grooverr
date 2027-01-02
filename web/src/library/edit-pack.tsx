import { type FormEvent, useId } from "react";

import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { useEditPack } from "@/library/use-edit-pack";
import { useSeries } from "@/library/use-series-order";

/** The name, series and year of a pack. An empty field is one that `Pack.ini` does not say. */
export function EditPack({ pack, onClose }: { pack: Pack; onClose: () => void }) {
  const edit = useEditPack();
  const { data: series = [] } = useSeries();
  const listId = useId();
  const wrong = fieldErrors(edit.error);
  const errors = {
    name: wrong["pack.display_name"],
    series: wrong["pack.series_display_name"],
    year: wrong["pack.year"],
  };
  const save = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const read = (name: string) => textOf(form, name).trim() || undefined;
    const displayName = read("name");
    const seriesDisplayName = read("series");
    const year = read("year");
    // Only what changed, so that the name of a folder does not get into the file.
    const paths = [
      displayName !== pack.displayName && "display_name",
      (seriesDisplayName ?? "") !== pack.seriesDisplayName && "series_display_name",
      Number(year ?? 0) !== pack.year && "year",
    ].filter((path) => path !== false);
    if (paths.length === 0) onClose();
    else {
      const next = {
        ...(displayName !== undefined && { displayName }),
        ...(seriesDisplayName !== undefined && { seriesDisplayName }),
        ...(year !== undefined && { year: Number(year) }),
      };
      edit.mutate({ path: pack.path, pack: next, updateMask: { paths } }, { onSuccess: onClose });
    }
  };
  return (
    <form className="grid gap-4" onSubmit={save}>
      <Field
        label="Name"
        name="name"
        defaultValue={pack.displayName}
        placeholder={pack.folderName}
        autoComplete="off"
        error={errors.name}
      />
      <Field
        label="Series"
        name="series"
        list={listId}
        defaultValue={pack.seriesDisplayName}
        placeholder={pack.seriesFolderName || "No series"}
        autoComplete="off"
        hint="Choose one, or write a new name."
        error={errors.series}
      />
      <datalist id={listId}>
        {series.map(({ path, displayName }) => (
          <option key={path} value={displayName}>
            {displayName}
          </option>
        ))}
      </datalist>
      <Field
        label="Year"
        name="year"
        type="number"
        min={1}
        defaultValue={pack.year || ""}
        placeholder="Not set"
        error={errors.year}
      />
      <p className="text-muted-foreground">The game shows it after its next start.</p>
      {edit.error && Object.values(errors).every((error) => error === undefined) && <ErrorNotice error={edit.error} />}
      <div className="flex flex-wrap justify-end gap-2">
        <Button type="button" variant="outline" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" disabled={edit.isPending}>
          Save
        </Button>
      </div>
    </form>
  );
}
