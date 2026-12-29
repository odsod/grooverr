# Correct packs and songs

From a pack with a wrong name, no series or the wrong sync to one that is right in the game.

Grooverr changes the files that the game reads, and keeps each original. So all of this can be taken back. It needs the `Editor` role.

## 1. Find what to correct

Page: `/docs/ListPacks,ListSongs,ListSeries`

- Packs without a series: `ListPacks` with `filter: 'series == null'`.
- Songs with ITG sync that nobody has corrected: `ListSongs` with `parent: "packs/-"` and `filter: 'sync == "ITG_SYNC"'`.
- Songs whose sync nobody knows: `filter: 'sync == "SYNC_UNKNOWN"'`. Do not guess it. Ask the person, or leave it.
- What Grooverr has corrected already: `filter: 'corrected'`.

## 2. Correct the name, series or year

Page: `/docs/UpdatePack`

Call `UpdatePack` with only the fields to correct:

```json
{ "path": "packs/itl-online-2024-e29c1c", "pack": { "seriesDisplayName": "ITL" } }
```

Packs with exactly the same `seriesDisplayName` are one series. Look in `ListSeries` first, and use a name that is there if it fits. For several packs, call `UpdatePack` once for each. To choose which series the game shows first, see `/docs/guides/order-series`.

## 3. Correct the sync

Page: `/docs/CorrectPackSync,CorrectSongSync`

Do this only if the person or the pack says that the songs have ITG sync. Grooverr takes 9 ms off. To call it again changes nothing.

- All songs of the pack: `CorrectPackSync`.
- Only some of them: `CorrectSongSync` for each.

Tell the person to use "Reload Songs/Courses" in the game. A normal start of DeadSync does not see a new offset.

## 4. Take it back

Page: `/docs/RestorePack,RestoreSong`

`RestorePack` puts all files of the pack back: name, series, year and the sync of all songs. `RestoreSong` does so for one song. After it, the game needs "Reload Songs/Courses" too.

If it fails with `FILE_CHANGED`, somebody changed the sync in the game after the correction. Ask the person before you send `force: true`, because their change is lost.
