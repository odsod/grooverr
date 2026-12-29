import { create } from "@bufbuild/protobuf";

import {
  type Playlist_Section,
  type Playlist_Section_Entry,
  Playlist_SectionSchema,
} from "@/gen/api/grooverr/v1/playlist_pb";

/** One line of a playlist, as in its file. With headings and songs in one list, a song moves to another section by itself. */
export type Line = { id: string } & (
  | { type: "heading"; name: string }
  | { type: "entry"; entry: Playlist_Section_Entry }
);

export function toLines(sections: Playlist_Section[]): Line[] {
  const seen = new Map<string, number>();
  // The same song or heading can be there twice.
  const idOf = (text: string) => {
    const count = (seen.get(text) ?? 0) + 1;
    seen.set(text, count);
    return `${text}#${count}`;
  };
  return sections.flatMap(({ displayName, entries }, index) => [
    ...(index > 0 || displayName !== ""
      ? [{ id: idOf(`heading:${displayName}`), type: "heading" as const, name: displayName }]
      : []),
    ...entries.map((entry) => ({ id: idOf(entry.line.value ?? ""), type: "entry" as const, entry })),
  ]);
}

export function toSections(lines: Line[]): Playlist_Section[] {
  const first = create(Playlist_SectionSchema, { displayName: "" });
  const sections = [first];
  for (const line of lines) {
    if (line.type === "heading") sections.push(create(Playlist_SectionSchema, { displayName: line.name }));
    else sections.at(-1)?.entries.push(line.entry);
  }
  // Only songs before the first heading need a section without a name.
  return first.entries.length > 0 ? sections : sections.slice(1);
}
