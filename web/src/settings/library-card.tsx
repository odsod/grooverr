import type { Library } from "@/gen/api/grooverr/v1/library_pb";
import { ChoiceRow } from "@/settings/choice-row";
import type { LibraryChoice } from "@/settings/use-library-state";
import { Videos } from "@/settings/videos";

type LibraryCardProps = {
  library: Library;
  /** Changes what Grooverr does with the songs. Not set for a person who cannot. */
  onChoice: ((choice: LibraryChoice) => void) | undefined;
};

/** What Grooverr does with the songs of all song folders. */
export function LibraryCard({ library, onChoice }: LibraryCardProps) {
  return (
    <section aria-label="Library" className="grid gap-2 rounded-lg border bg-card p-3 text-card-foreground">
      <ChoiceRow
        title="Check if songs are in sync"
        text={
          library.syncMeasurementEnabled
            ? "Listens to the music of each song once, in the background. Changes no files."
            : "Off. What was found before stays."
        }
        isOn={library.syncMeasurementEnabled}
        onChange={onChoice && ((syncMeasurementEnabled) => onChoice({ syncMeasurementEnabled }))}
      />
      <Videos library={library} onKeep={onChoice && ((videosKept) => onChoice({ videosKept }))} />
    </section>
  );
}
