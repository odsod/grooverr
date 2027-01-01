---
name: grooverr
description: Manage a dance game library with Grooverr. Use this skill when the user asks about simfiles, packs, songs, charts, series, sync, playlists, courses, scores, favorites, or downloads for a dance game such as StepMania, ITGmania, or DeadSync.
---

# Grooverr

Grooverr is a server for dance game libraries, players, playlists, and downloads.

## Environment

You need two environment variables:

- `GROOVERR_URL`: base address of the Grooverr server, without a trailing slash.
- `GROOVERR_API_KEY`: API key of the user you act for.

If either variable is missing, stop and ask the user to set it, unless they gave you the address, and a guide of the server that you follow says how to make the key. Do not guess the address or call the server without a key.

Never print, echo, or log `GROOVERR_API_KEY`. Pass it directly from the environment in your HTTP request header, and keep it out of error messages and replies.

## Start here

Read `$GROOVERR_URL/docs` first in every session, before you call the API:

```sh
curl -sS "$GROOVERR_URL/docs"
```

That page needs no key. It shows how to send requests and read errors, and it lists all current guides and API methods. Read the guide and method pages that fit the task before you make changes.
