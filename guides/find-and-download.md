# Find and download songs

From a name or a link to songs in the library, and into the game.

## 1. Check the library first

Page: `/docs/ListPacks,ListSongs`

For a pack or song name, search the library before you ask external sites:

- `ListPacks` with `filter: 'search("...")'`
- `ListSongs` with `parent: "packs/-"` and `filter: 'search("...")'`

A pack of the library has the `event` and the `tags` that the sites know. So `ListPacks` with `filter: 'event == "events/..."'` or `'"stream" in tags'` finds what the
person has already. For its plays, step artists and date, use `ListPublications` with `filter: 'pack == "packs/..."'`.

If the library already has the song or complete pack, stop and tell the person. A pack with `incomplete: true` is missing songs; you can complete it by downloading the `packRelease` of its publication.

If the person gave a direct archive URL, skip to step 3.

## 2. Search the catalogue

The catalogue has the packs of all sites, once each. A pack there is a publication.

Page: `/docs/ListPublications,ListPublicationSongs,GetPublicationStats,GetReleasePreview,GetSite,ListSiteProfiles,ListSitePlays`

For a name:

- A pack: `ListPublications` with `filter: 'search("...")'`.
- A song: `ListPublicationSongs` with `parent: "publications/-"` and `filter: 'search("...")'`.

If the person asks for something good and names nothing, use `ListPublications` with one of these filters. Add `pack == null` to each, for what the library does not have:

- What people play now: `orderBy: "-arrowcloud_weekly_play_count"`, without a filter. For songs at a level, call `ListPublicationSongs` with the same order and
  `min_level <= 11 && max_level >= 9`: it gives the songs of the most played packs first.
- By another number of one site: sort by `-arrowcloud_popularity`, `-arrowcloud_weekly_player_count` or `-etterna_online_play_count`. A field with the name of a site is what that site measures. Do not add up or compare the numbers of two sites. The plays on Etterna Online are of all time and on a keyboard.
- For the level of the person: `chart_count(9, 11) >= 10`. It leaves out the packs whose levels no site knows. Say so, and do not search for those one by one, because each search asks the sites. It counts charts, and a song can have several, so do not say that they are songs. If the person wants the number of songs, read the songs of the packs that you propose.
- By kind: `"stream" in tags`. It leaves out the packs without tags.
- Of an event: `event == "events/..."`. `ListEvents` has the paths.
- By a step artist: `"step-artists/..." in step_artists`. `ListStepArtists` has the paths, and finds who is popular or still makes packs: sort by `-arrowcloud_weekly_play_count`, `-itgcontent_score` or
  `-latest_publish_time`. Those plays are of whole packs, also of those by many people, so do not say that they are of the charts of one person. For packs with only some songs by them, use `has_songs_by("step-artists/...")`, which asks a site.

- What somebody plays: `played_by("sites/.../profiles/...")` in both lists gives the last played first. `ListSiteProfiles` with `parent: "sites/-"` has the players that Grooverr reads with
  `filter: "monitored"`. With `search("...")` it asks the sites, and the person must say who is the right one. To read somebody new, an `Editor` sets `monitored` with `UpdateSiteProfile`. The first reading takes some minutes. `ListSitePlays` has each play by itself, with its score.

For what you found:

- If `pack` is set, the library has it. Call `GetPack` to see if `incomplete` is true. If `song` is set on a song, the library has that song.
- A field that is not set is not known. It is not zero.
- Check `unreachable`: what these sites know is missing or old here. Call `GetSite` and look at `state`:
  - `INITIALIZING`: it is read for the first time. Ask again after some seconds, before you say that there is nothing.
  - `UPDATING`: it is read again because somebody asked. The results are those of the last reading. Wait only if the person wants what is new.
  - `SUSPENDED` or `FAILED`: it is down. Tell the person why, and go on. What it said before is still in the results.
- To see the songs of a pack without downloading it, call `ListPublicationSongs` with the publication as `parent`.
- What people play now: `ListPublicationSongs` with `parent: "publications/-"`, `order_by: "-arrowcloud_weekly_play_count"` and `filter: "!repeat"`, so that a song in several packs is
  there once. Add a level, such as `min_level <= 11 && max_level >= 9`.
- For the plays and players of each chart of one pack, call `GetPublicationStats`. Do not call it for each pack of a list, because it asks a site.
- If a person wants to hear or see a song first, call `GetReleasePreview` with its `releasePreview`. It can take some seconds, because the server gets the song from the site. A download of it after that asks the site for no file.

## 3. Confirm before a large download

`CreateDownload` needs the `Editor` role. If the server refuses for lack of rights, tell the person which release or URL to download.

Page: `/docs/GetRelease`

Before you download a whole pack, call `GetRelease` with the first of its `releases`. Tell the person `sizeBytes` (a string in JSON) and `songCount`, and ask them to confirm. Offer a single song instead if `ListPublicationSongs` lists the songs.

The order of `releases` is that of the sites in the settings. To complete a pack of the library with `incomplete: true`, download the `packRelease` of its publication.

If `packRelease` is not set, nobody knows which copy the library has. If the person knows where it is from, or wants to complete it, call `GetRelease` for each of the `releases` of its publication, show `songCount` and
`sizeBytes`, and set the one that they choose: `LinkPublication` with `{"path": "publications/...", "release": "sites/.../releases/..."}`. It changes no file. Do not guess it.

## 4. Start and follow the download

Page: `/docs/ListSongFolders,CreateDownload,BatchCreateDownloads,GetDownload,RetryDownload,DeleteDownload`

Each download names the song folder that it goes to. Call `ListSongFolders`. If only one has `writable: true`, use it. If several do, ask the person where the songs must go. To complete a pack, use the `songFolder` of the pack.

Call `CreateDownload` with either `release` or `url`. The first of `releases` is the best one:

```json
{
  "download": {
    "release": "sites/stepmania-online/releases/pack-1234",
    "song_folder": "song-folders/deadsync-songs-5b0c1e"
  }
}
```

For many, such as all packs of an event, call `BatchCreateDownloads` once, with one of these for each in `requests`. All of them are in the list then, or none. Follow them with `ListDownloads`.

Poll `GetDownload` every 2 seconds while `state` is `PENDING`, `DOWNLOADING`, or `IMPORTING`.

When it reaches an end state:

- `SUCCEEDED`: the songs are in the library. Use `song` (for one song) or `packs` with `ListSongs` (for a pack) to get their paths. Songs with only a `.dwi` are converted. One that cannot be has `problems` that say why.
- `FAILED`: nothing entered the library. Check `problems`:
  - `SITE_DOWN`: call `RetryDownload` after the site recovers.
  - `SITE_BLOCKED`: do not retry today. Use the next of `releases`, or give the person the `pageUrl` of the release, to get the file in a browser and upload it.
  - `NOT_IN_ARCHIVE`: download the whole pack instead.
  - `LINK_UNSUPPORTED`: do not retry. Give the person the link, to get the file in a browser and upload it.
  - `ARCHIVE_REFUSED` or `SITE_CHANGED`: do not retry; call `DeleteDownload` and use the next of `releases`. If the message says that the library has another copy, show it to the person: to get this one, an
    Admin deletes the pack first.

## 5. Tell the person how to see them

Page: `/docs/BatchAddPlaylistSongs`

The game reads the same files as Grooverr. New songs show there at its next start, or after "Reload Songs/Courses" in its menu. If the game runs on another machine, the files must be synced to it first.

Offer to put the songs on a playlist with `BatchAddPlaylistSongs`, so that the person finds them. If the new pack has no `seriesDisplayName`, or its songs have an unknown `sync`, see the guide "Correct packs and songs".
