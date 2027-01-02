import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { useNames } from "@/discover/use-catalogue";
import { labelsOf, type LibrarySearch } from "@/library/search";
import { useSongFolderName } from "@/settings/use-song-folders";

type NothingFitsProps = { title: string; search: LibrarySearch; onChange: (change: LibrarySearch) => void };

/** Why a search in the library is empty: what it asks for, and a button that takes each of it away. As in Discover. */
export function NothingFits({ title, search, onChange }: NothingFitsProps) {
  const names = useNames();
  const folderName = useSongFolderName();
  const labels = labelsOf(search, (path) => folderName(path) ?? names.event(path));
  // Another style can empty a list too.
  if (labels.length === 0) return <Notice title={title}>Nothing is in this style.</Notice>;
  return (
    <Notice
      title={title}
      action={
        <ul className="flex flex-wrap gap-2">
          {labels.map(({ text, without }) => (
            <li key={text} className="max-w-full">
              <Button variant="outline" className="h-8 max-w-full px-3" onClick={() => onChange(without)}>
                <span className="truncate">Take “{text}” away</span>
              </Button>
            </li>
          ))}
        </ul>
      }
    >
      Nothing fits {labels.map(({ text }) => `“${text}”`).join(" and ")}.
    </Notice>
  );
}
