# Find and download songs

From a name or a link to songs in the library, and into the game.

## 1. Check the library first

Page: `/docs/ListPacks,ListSongs`

For a pack or song name, search the library before you ask external sites:

- `ListPacks` with `filter: 'search("...")'`
- `ListSongs` with `parent: "packs/-"` and `filter: 'search("...")'`

If the library already has the song or complete pack, stop and tell the person. A pack with `incomplete: true` is missing songs; you can complete it by downloading it again.

If the person gave a direct archive URL, skip to step 3.

## 2. Search indexers

If the person asks for something good and names nothing, start with a ranking: `/docs/ListRankings,ListRankingEntries`. With the filter `pack == null && size(releases) > 0`, a ranking of packs gives those that the library does not have and that can be downloaded.

Page: `/docs/ListReleases,GetRelease,GetReleasePreview,GetIndexer`

Call `ListReleases` with `parent: "indexers/-"` and `filter: 'search("...")'`.

- On a `SONG` release, check `song` (`pack` only means its pack is in the library). On a `PACK` release, check `pack`; if it is set, call `GetPack` to see if `incomplete` is true.
- Check `unreachable`: if an indexer failed, call `GetIndexer` to see why and tell the person. The other results are still valid.
- To see the songs inside a pack without downloading it, call `ListReleases` with `filter: 'packRelease == "indexers/.../releases/..."'`. Call `GetRelease` on a song release if you need its full `steps`.
- If a person wants to hear or see a song first, call `GetReleasePreview` with the path of the song release and `/preview`. It can take some seconds, because the server gets the song from the site. A download of it after that asks the site for no file.

## 3. Confirm before a large download

`CreateDownload` needs the `Editor` role. If the server refuses for lack of rights, tell the person which release or URL to download.

Before you download a whole pack or a large archive, check `sizeBytes` (a string in JSON) and `songCount`, and ask the person to confirm. Offer to download a single song instead when the pack lists song releases.

## 4. Start and follow the download

Page: `/docs/CreateDownload,GetDownload,RetryDownload,DeleteDownload`

Call `CreateDownload` with either `release` or `url`:

```json
{ "download": { "release": "indexers/zenius-i-vanisher/releases/pack-1234" } }
```

Poll `GetDownload` every 2 seconds while `state` is `PENDING`, `DOWNLOADING`, or `IMPORTING`.

When it reaches an end state:

- `SUCCEEDED`: the songs are in the library. Use `song` (for one song) or `packs` with `ListSongs` (for a pack) to get their paths.
- `FAILED`: nothing entered the library. Check `problems`:
  - `SITE_DOWN` or `INDEXER_NEEDS_COOKIE`: call `RetryDownload` after the site recovers or an Admin fixes the cookie.
  - `NO_ARCHIVE`: list the pack's songs with `packRelease` and download them one by one.
  - `NOT_IN_ARCHIVE`: download the whole pack instead.
  - `LINK_UNSUPPORTED`: do not retry. Give the person the link, to get the file in a browser and upload it.
  - `ARCHIVE_REFUSED` or `INDEXER_CHANGED`: do not retry; call `DeleteDownload` and use another source.

## 5. Tell the person how to see them

Page: `/docs/BatchAddPlaylistSongs`

The game reads the same files as Grooverr. New songs show there at its next start, or after "Reload Songs/Courses" in its menu. If the game runs on another machine, the files must be synced to it first.

Offer to put the songs on a playlist with `BatchAddPlaylistSongs`, so that the person finds them. If the new pack has no `seriesDisplayName`, or its songs have an unknown `sync`, see the guide "Correct packs and songs".
