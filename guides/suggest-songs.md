# Suggest songs

From the wish of a person to songs on a playlist, with a reason.

## 1. Pick the player and read their taste

Page: `/docs/ListPlayers,GetPlayerStats,ListFavorites,ListPlays,ListPlaylists`

First call `ListPlayers`, and take the `path` of the player that the person means. Ask if it is unclear. Use that path in all calls below.

Read these before you pick songs:

- `GetPlayerStats` with `/stats` after the path: levels, pass rates, and `topArtists`.
- Some plays can be only from a site. Those have no `playTime`, and `receiveTime` says when the site got them. Do not say that they were danced then.
- `ListFavorites` with the player as `parent`: hearts on charts, packs, and series.
- `ListPlays` with the player as `parent`: recent plays (newest first) or failed charts when the wish is about recent sessions.
- `ListPlaylists` with `filter: 'player == "players/..." || player == null'`: find the player's `Not for me` list and target playlist (usually `Suggestions`).

## 2. Find candidates in one filter

Page: `/docs/ListCharts`

Call `ListCharts` with one CEL filter that combines the player's level, steps type, wish, and exclusions (`!played_by`, `!in_playlist`). Set `orderBy` to `"random"` to avoid alphabetical order.

```json
{
  "filter": "stepsType == \"DANCE_SINGLE\" && steps.exists(s, s.level >= 7 && s.level <= 9) && !played_by(\"players/f4f07511-6e93-41cf-bf6f-6eb1c96b719a\") && !in_playlist(\"playlists/not-for-me-d81123\")",
  "orderBy": "random",
  "maxPageSize": 25
}
```

Pick songs from `results[].steps[].song`. If the wish is broad or returns too few results, loosen one constraint and tell the person what you changed.

## 3. Add songs with a section heading

Page: `/docs/CreatePlaylist,BatchAddPlaylistSongs,GetPlaylist,UpdatePlaylist`

If the target playlist does not exist yet, call `CreatePlaylist` with `displayName` (such as `"Suggestions"`) and `player`.

Use `BatchAddPlaylistSongs` to append songs without overwriting changes that others made. Put the reason in `section`, and repeat the playlist `path` in every item of `requests`:

```json
{
  "path": "playlists/suggestions-a1b2c3",
  "requests": [
    {
      "path": "playlists/suggestions-a1b2c3",
      "song": "packs/itl-online-2024-e29c1c/songs/get-lucky-c86adc",
      "section": "Fast 8s without crossovers"
    }
  ]
}
```

Only use `UpdatePlaylist` when you must reorder or remove songs. Call `GetPlaylist` first, send back its `etag`, and keep every `unresolvedSong` entry unchanged. If the update fails because the playlist changed, read it again and merge.

The playlist shows in the game after its next load of the profile, and after the sync if the game runs on another machine.
