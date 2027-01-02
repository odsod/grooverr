/** What read-only means, one time for all that are. It is a choice and no fault (ADR-0056). */
export function ReadOnlyNote() {
  return (
    <p className="text-muted-foreground">
      Grooverr changes nothing in what is read-only. Search, sound and scores work. Hearts, lists, downloads and
      corrections need to write. For them, mount the folder without <code>:ro</code>, and start Grooverr again.
    </p>
  );
}
