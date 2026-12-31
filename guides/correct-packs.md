# Correct packs and songs

From a pack with a wrong name, no series or the wrong sync to one that is right in the game.

Grooverr changes the files that the game reads, and keeps each original. So all of this can be taken back. It needs the `Editor` role.

## 1. Find what to correct

Page: `/docs/ListPacks,ListSongs,ListSeries`

- Packs without a series: `ListPacks` with `filter: 'series == null'`.
- Songs with ITG sync that nobody has corrected: `ListSongs` with `parent: "packs/-"` and `filter: 'sync == "ITG_SYNC"'`.
- Songs whose sync nobody knows: `filter: 'sync == "SYNC_UNKNOWN"'`. Do not guess it. Ask the person, or leave it.
- Songs that the game cannot read: `filter: 'problems.size() > 0'`. The message of each says if ConvertSong can help.
- What Grooverr has corrected already: `filter: 'corrected'`.

## 2. Correct the name, series, sort title or year

Page: `/docs/UpdatePack`

Call `UpdatePack` with only the fields to correct:

```json
{ "path": "packs/itl-online-2024-e29c1c", "pack": { "seriesDisplayName": "ITL" } }
```

Packs with exactly the same `seriesDisplayName` are one series. Look in `ListSeries` first, and use a name that is there if it fits. To put many packs into series, see `/docs/guides/organize-packs`. To choose which series the game shows first, see `/docs/guides/order-series`.

## 3. Give a pack a banner

Page: `/docs/UploadPackBanner`

- Packs without one have no `bannerUrl`. Look at the page of the pack first (`pageUrl`): some makers show a banner there.
- Show the person the image before you send it.
- `image` is the content of a PNG or JPEG file in base64. It is long, so write the request to a file and send that:

```sh
jq -n --arg path "packs/dance-pack-3-1f0c2a" --rawfile image <(base64 -w0 banner.png) '{path: $path, image: $image}' > request.json
```

The images of the pack stay as they are. To send another image replaces only the one that you sent before.

## 4. Correct the sync

Page: `/docs/CorrectPackSync,CorrectSongSync,BatchCorrectPackSyncs,BatchCorrectSongSyncs`

Do this only if the person or the pack says that the songs have ITG sync. Grooverr takes 9 ms off. To call it again changes nothing.

- All songs of a pack: `CorrectPackSync`. Of several packs: `BatchCorrectPackSyncs`.
- Only some songs: `CorrectSongSync` for one, `BatchCorrectSongSyncs` for more, also from different packs.

Tell the person to use "Reload Songs/Courses" in the game. A normal start of DeadSync does not see a new offset.

## 5. Convert old songs

Page: `/docs/ConvertPack,ConvertSong`

DeadSync does not read a `.dwi`. Grooverr can make an `.sm` of it, and the `.dwi` stays. New downloads are converted already.

- All songs of a pack: `ConvertPack`. Then look with `ListSongs` for songs that still have `problems`: their message says why they cannot be converted.
- One song: `ConvertSong`. If it cannot be converted, the call fails with the reason.

Tell the person to use "Reload Songs/Courses" in the game.

## 6. Take it back

Page: `/docs/RestorePack,RestoreSong,BatchRestorePacks,BatchRestoreSongs`

`RestorePack` puts all files of the pack back: name, series, sort title, year, banner and the sync of all songs. It also deletes each `.sm` that Grooverr made of a `.dwi`. `RestoreSong` does so for one song. For more than one, `BatchRestorePacks` and `BatchRestoreSongs` restore all or none. After it, the game needs "Reload Songs/Courses" too.

If it fails with `FILE_CHANGED`, somebody changed a file after the correction, such as the sync in the game. Ask the person before you send `force: true`, because their change is lost.
