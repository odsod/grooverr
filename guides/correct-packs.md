# Correct packs and songs

From a pack with a wrong name, no series or the wrong sync to one that is right in the game.

Grooverr changes the files that the game reads, and keeps each original. So all of this can be taken back. It needs the `Editor` role.

## 1. Find what to correct

Page: `/docs/ListPacks,ListSongs,ListSeries`

- Packs without a series: `ListPacks` with `filter: 'series == null'`.
- Songs whose arrows are not in time with the music: `ListSongs` with `parent: "packs/-"` and `filter: 'sync_measurement.state == "OUT_OF_SYNC"'`.
- Songs where the measurement is not sure: `filter: 'sync_measurement.state == "UNCERTAIN"'`. A person must listen to them. MP3 files that measure as out of sync are here too, also with a high `confidence`. `audio_format` says which those are.
- Songs whose music can sound poor: `filter: 'audio_format == "MP3" && audio_bitrate_kbps < 128'`. Grooverr cannot make them better, but a site can have a better copy.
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

Page: `/docs/UpdateSong,BatchUpdateSongs,UpdatePack`

Grooverr measures each song by itself. `syncMeasurement` of a song has the result:

- `state`: if the arrows are in time with the music. Believe this one, and not the numbers alone.
- `biasSeconds`: how much too early the arrows are. Near 0.009 is ITG sync: the makers for the arcade game In The Groove did this on purpose.
- `offsetSeconds`: the offset that Grooverr suggests. The offset that the song has is `offsetSeconds` of the song itself.

A song without `syncMeasurement` is not measured yet. If `problems` is set there, it cannot be measured.

To correct a pack:

1. List all its songs, with `includeCopies: true`. Show the person which songs change, and from which offset to which. Name also those that you leave alone: the uncertain ones, and those without a measurement.
2. When they agree, write the offsets with `BatchUpdateSongs`. It writes all or none.
3. Then say that the pack is right, with `UpdatePack`. Without this, ITGmania takes 9 ms off songs that are right already. Do it also if only the pack is wrong and its songs are in sync.

```json
{ "path": "packs/itl-online-2024-e29c1c", "pack": { "sync": "NULL_SYNC" } }
```

This makes the request of step 2 from the answer of `ListSongs`:

```sh
jq '{requests: [.results[] | select(.syncMeasurement.state == "OUT_OF_SYNC")
  | {path, song: {offsetSeconds: .syncMeasurement.offsetSeconds}}]}' songs.json > request.json
```

If the person knows that the whole pack has ITG sync, take 9 ms off each song in place of it: send its `offsetSeconds` minus 0.009. Do this only once, because it starts from the offset that the song has now.

Two things to know:

- To correct only one song of a pack that does not say `NULL_SYNC` is not enough for ITGmania. Tell the person, and suggest the whole pack.
- Tell the person to use "Reload Songs/Courses" in the game. A normal start of DeadSync does not see a new offset.

To see how far the measuring is, call `ListJobs` with `filter: 'type == "LIBRARY_SYNC_MEASUREMENT"'`. An Admin can turn it off with `UpdateLibrary`.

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
