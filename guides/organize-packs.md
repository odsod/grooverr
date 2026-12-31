# Put packs into series

From a long list of packs to a few series, each with its packs in the right order.

The game shows the packs of a series below one heading. Grooverr writes the series into the files of the packs, and keeps each original. So all of this can be taken back. It needs the `Editor` role.

## 1. Read what is there

Page: `/docs/ListPacks,ListSeries`

- The series that exist: `ListSeries`.
- All packs, also those that have a series: `ListPacks` with `orderBy: "sort_title"` and `maxPageSize: 1000`. That is the order of the game.
- Only those without one: `filter: 'series == null'`.

## 2. Find the groups

Good signs that packs belong together:

- The same name with another number, year or season, such as `Dance Pack 3` and `Dance Pack 5`.
- The same `event`, or a name that starts as a series that exists. Then use exactly the `displayName` of that series.
- The same game, such as the parts of one arcade series.

Leave a pack alone if:

- It is the only one of its kind. A series with one pack only adds a step for the player.
- It shares only a word or the name of its maker with others. Ask the person, or leave it.

Do not change a series that the maker wrote, unless the person asks for it or it is the same series with another spelling.

## 3. Give the packs of a series an order

The game sorts them by `sortTitle`, or by the name if there is none. It compares text, so `10` comes before `2`. If the names are in the wrong order, give all packs of the series a `sortTitle` with the same number of digits: `Dance Pack 03`, `Dance Pack 05`, `Dance Pack 10`. For years or dates that are in the names already, there is nothing to do.

The game does not show the `sortTitle` in its list. Do not change `displayName` for the order.

## 4. Ask first

Page: `/docs/BatchUpdatePacks`

Call `BatchUpdatePacks` with `validateOnly: true`:

```json
{
  "requests": [
    {
      "path": "packs/dance-pack-3-1f0c2a",
      "pack": { "seriesDisplayName": "Dance Pack", "sortTitle": "Dance Pack 03" }
    },
    {
      "path": "packs/dance-pack-10-88ab3e",
      "pack": { "seriesDisplayName": "Dance Pack", "sortTitle": "Dance Pack 10" }
    }
  ],
  "validateOnly": true
}
```

- Each request is the same as one of `UpdatePack`. Send only the fields that change.
- One call takes 1000 packs, so put all series in one.
- If some requests are wrong, the error names each of them, such as `requests[4].path`. Nothing was changed.

Show the person each series with its packs, in the order of the game. Name the packs that you are not sure about, and those that you left out. Wait until they agree.

If a series gets another name, say two things before it: the hearts of players on the old name do not fit any more, and the series loses its place in the order.

## 5. Do it

Send the same call without `validateOnly`. Either all packs change or none. If it fails with `BLOCKED_BY_PROBLEM`, the error names the folder that a person must correct.

Then offer to put the series that the person plays most at the top: `/docs/guides/order-series`.

Tell the person that the game shows it at its next start, when it has the files.

## Take it back

Page: `/docs/BatchRestorePacks`

`BatchRestorePacks` puts packs back as their makers wrote them, with their sync too. To undo only the series, send the old values with `BatchUpdatePacks`. To clear a field, name it in `updateMask` and leave it out of `pack`.
