---
status: accepted
date: 2027-01-01
---

# ADR-0047: One way to build a table, with columns to choose

## Context

- All that a person compares is a table ([ADR-0033](0033-places-and-patterns.md)). But each list builds its own rows, widths and headings, so the
  same fact has another width and place from list to list.
- People compare different things, and there is more to show than fits.
- The lists differ in all but their columns: packs fold and open, plays have days, charts are thousands of rows, a playlist has its own order.
- The server sorts and filters. The page shows what it gets.
- A component that does all of this for each list grows with each list. Its columns can still be simple.

## Decision

**A small set of parts that share the columns. A list puts them together, and keeps what is special about it.**

| Part               | Does                                                                                            |
| ------------------ | ----------------------------------------------------------------------------------------------- |
| A column           | Says what it is called, its width, its side, its cell, and its few words for a narrow row       |
| `useColumns`       | The table of TanStack, with the choice of the person and the room as its state                  |
| `TableHeading`     | The names of the columns, the sorting, the menu of the columns, and "Select"                    |
| `TableRow`         | The cells in line with the heading, the press on the row, the open row, the line below the name |
| The list around it | Groups, folding, what opens below a row, pages, and drawing only the rows that show             |

### TanStack Table holds the columns

- **Columns are its `ColumnDef`, and the choice of a person is its `columnVisibility` and `columnOrder`** ([ADR-0015](0015-web-stack.md)). We
  use its names and types as they are, and put no column type of our own around them.
- **Ours is only what it does not know,** in the `meta` of a column: the fact, and the words for a narrow row.
- Only its features for order, visibility and sorting are in the page. Sorting is `manualSorting`, because the server does it.
- **Columns are made outside of the component,** so that a cell is not built again at each render.

### The API sorts and filters

- **The ID of a column is the name of its field in the schema,** such as `length_seconds` or `stats.movement_rating`. So nothing translates
  between a column, `order_by` and `filter`.
- **The sorting is the `order_by` of AEP-132,** such as `-length_seconds`, in the address and in the call. A press on a heading writes it. A column can
  be sorted only if the list of the API takes its field.
- **Each filter of the page is a part of one `filter` in CEL** (AEP-160). The filters stay a control of their own
  ([ADR-0033](0033-places-and-patterns.md#search-is-a-mode)), because a person also filters by what no column shows.
- **The browser never sorts or filters a list that comes in pages.** It would do so only with the rows that it has.

### Columns

- **A fact is described once,** with its name, width and side: BPM, length, level, plays. A table adds only how to read it from its row. So it looks the same everywhere.
- **One column is the name.** It always shows, and takes the room that is left. Only what tells rows apart stands before it, and always shows too:
  the picture of a pack, the level of a chart or a play, the place in a course.
- **A number that a thing has many of,** such as the peak of each chart of a song, is the range with a bar for each difficulty. One
  number, such as the highest, would hide the rest.
- **Buttons such as "Get" and the heart are last, and always show.** They are no facts to compare.
- **The box that selects a row is first,** and is there only while a person selects ([ADR-0033](0033-places-and-patterns.md#many-songs-at-once)). `useColumns` takes its room away from the columns.
- A column that depends on a site that is off is not there, also not in the menu. The choice stays, and holds again when the site is on.
- **The column that a list is sorted by always shows,** because else nobody sees why the order is so.

### Room

- **The order of the columns is also their importance.** If there is no room for all, those at the end go first. So a person decides with one
  control what a narrow page shows.
- **What does not fit goes to the line below the name,** as a few words, such as "24 songs · 180 BPM". The line is cut at the edge.
  What a person presses there, such as the link to a pack, or needs to see as it is, such as levels, stays so below the name.
- The room of the list decides, and not the window. Nothing scrolls sideways.

### The choice of a person

- **A menu in the heading** has all columns in their order. Each can be shown, hidden and moved, with the mouse, a finger or the keyboard.
  A column that is on but has no room says so. "Set back" gives the columns of Grooverr again. The menu is there on a phone too.
- **One choice for each kind of row:** packs, songs, songs in Discover, charts, plays, events, step artists, songs of a course, players of sites, and what those played. So a pack looks the same
  in Library and in Discover. A song in Discover is a kind of its own, because a site knows other facts about it.
- **The browser keeps it,** as it keeps the closed series.
- **It keeps only what the person changed.** So a better default still reaches those who changed something else, and a new column shows in its
  usual place.

### What is a table

| Table                                                                                                             | Simple rows                                                                        |
| ----------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Packs, songs, charts, plays, events, step artists, the songs of a course, players of sites, and what those played | The playlists and courses in Picks, all editors whose lines move, and the settings |

- **A table where the order means something cannot be sorted:** a playlist, a course.
- For a screen reader it is a table too, with rows, cells, and the column that sorts it.

## Alternatives considered

### One component with an option for each need

- A list is then only data. But folding, groups, long lists, phones and open rows each add options, and each option must work with all others.

### Columns of our own, without TanStack Table

- Less code that we do not control, because the server sorts and filters, and only the order and the visibility of columns are left.
  But it is a second way to describe a column, and everybody knows the first one.

### The choice on the server, with the user

- The same on each device. But a phone and a computer need different columns, and it costs a resource in the API. It can come later,
  because what is kept stays the same.

### A fixed width of the page for each column

- No measuring. But it is right only for the default columns: who hides three gets empty room and not the next column.

### Dragging the headings, and changing widths

- Direct. But a press on a heading sorts, a phone has little room for it, and the menu does the same. Widths are known for each fact.

## Consequences

- A list has a few more lines than with one large component, and no option for another list.
- The page measures the room of each list.
- A new fact is described once, and then any table can have it.
- The songs of an open pack get a heading, which they do not have today.
