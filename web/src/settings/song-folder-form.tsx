import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import type { SongFolderValues } from "@/settings/use-song-folders";

type SongFolderFormProps = {
  /** Not set for a new one. */
  songFolder?: SongFolderValues;
  /** The word on the button. */
  name: string;
  isBusy: boolean;
  error: unknown;
  onSubmit: (values: Partial<SongFolderValues>) => void;
};

/** Where the packs are, and what to call the place. */
export function SongFolderForm({ songFolder, name, isBusy, error, onSubmit }: SongFolderFormProps) {
  const fields = fieldErrors(error);
  const errors = { directory: fields["song_folder.directory"], name: fields["song_folder.display_name"] };
  return (
    <form
      className="grid gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        const [directory, displayName] = [textOf(form, "directory").trim(), textOf(form, "name").trim()];
        onSubmit({ directory, ...(displayName && { displayName }) });
      }}
    >
      <Field
        label="Folder"
        name="directory"
        defaultValue={songFolder?.directory}
        placeholder="/data/songs"
        hint="The full path, as Grooverr sees it. Packs are directly in it."
        error={errors.directory}
        autoComplete="off"
        required
      />
      <Field
        label="Name"
        name="name"
        defaultValue={songFolder?.displayName}
        placeholder={songFolder ? "" : "Made from the folder"}
        error={errors.name}
        autoComplete="off"
        required={songFolder !== undefined}
      />
      {error !== null && Object.values(errors).every((each) => each === undefined) && <ErrorNotice error={error} />}
      <Button type="submit" variant={songFolder ? "default" : "outline"} disabled={isBusy} className="justify-self-end">
        {name}
      </Button>
    </form>
  );
}
