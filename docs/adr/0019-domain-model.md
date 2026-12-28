# ADR-0019: Domain model

## Status

Proposed

## Date

2026-12-28

## Context

- The database, the API and the code need one set of things, with clear identities and
  borders.
- Suggestions, history, undo and `dryRun` all describe something that a user wants to
  change.

## Decision

### Five subdomains

```mermaid
flowchart TB
  subgraph changes["CHANGES: what users do and suggest"]
    direction LR
    change["Change"] ~~~ item["Item"] ~~~ rejection["Rejection"]
  end
  subgraph access["ACCESS: who can do what"]
    direction LR
    user["User"] ~~~ key["Key"] ~~~ session["Session"]
  end
  subgraph discovery["DISCOVERY: how songs get here"]
    direction LR
    source["Source"] ~~~ find["Find"] ~~~ download["Download"] ~~~ origin["Origin"]
  end
  subgraph players["PLAYERS: what someone likes and plays"]
    direction LR
    player["Player"] ~~~ favorite["Favorite"] ~~~ playlist["Playlist"] ~~~ score["Score"]
  end
  subgraph library["LIBRARY: what we have, and what the game shows"]
    direction LR
    pack["Pack"] ~~~ song["Song"] ~~~ chart["Chart"] ~~~ course["Course"] ~~~ view["View"] ~~~ sync["Sync choice"]
  end
  changes -- "made by" --> access
  changes -- "starts downloads" --> discovery
  changes -- "edits lists" --> players
  changes -- "chooses songs" --> library
  access -- "a user can be a player" --> players
  players -- "likes and plays" --> library
  discovery -- "brings songs" --> library
  classDef files fill:#dbeafe,stroke:#2563eb,color:#111
  classDef db fill:#fef3c7,stroke:#d97706,color:#111
  classDef memory fill:#f3f4f6,stroke:#6b7280,color:#111
  class pack,song,chart,course,view,player,favorite,playlist,score files
  class sync,source,download,origin,user,key,session,change,item,rejection db
  class find memory
```

**Blue** lives in files, **yellow** in the database, and **grey** only in memory.

An arrow means "knows about". The library knows nobody, and nobody knows about changes. So
each part can be understood and tested with only the parts below it.

### Entities

One diagram for each subdomain. A name with a subdomain in brackets belongs to that one.

#### Library

What we have, and what the game shows.

```mermaid
erDiagram
  direction LR
  PACK["Pack"]
  SONG["Song"]
  VIEW["View"]
  CHART["Chart"]
  COURSE["Course"]
  SYNC["Sync choice"]
  PACK ||--o{ SONG : contains
  VIEW }o--o{ SONG : shows
  SONG }|--o{ CHART : contains
  COURSE }o--o{ SONG : "plays in a row"
  SONG ||--o| SYNC : "can have"
```

| Entity          | Is                                                                                                              | Identity                | Home     |
| --------------- | --------------------------------------------------------------------------------------------------------------- | ----------------------- | -------- |
| **Pack**        | A folder of songs, as published                                                                                 | Folder name             | Files    |
| **Song**        | A folder in one pack                                                                                            | Pack and song folder    | Files    |
| **Chart**       | One set of steps. Several songs can contain it                                                                  | Chart hash              | Files    |
| **Course**      | Songs played in a row, with rules such as lives. An entry names a song, or a way to pick one, such as at random | Path of its `.crs` file | Files    |
| **View**        | The songs that a game shows                                                                                     | Name, such as `arcade`  | Files    |
| **Sync choice** | What a person says about the sync of a song ([ADR-0010](0010-sync-correction.md))                               | Song                    | Database |

#### Players

What a person likes and plays.

```mermaid
erDiagram
  direction LR
  PLAYER["Player"]
  FAVORITE["Favorite"]
  PLAYLIST["Playlist"]
  SCORE["Score"]
  CHART["Chart (Library)"]
  PACK["Pack (Library)"]
  COURSE["Course (Library)"]
  SONG["Song (Library)"]
  PLAYER ||--o{ FAVORITE : has
  PLAYER |o--o{ PLAYLIST : has
  PLAYER ||--o{ SCORE : has
  FAVORITE }o--o| CHART : marks
  FAVORITE }o--o| PACK : "or marks"
  SCORE }o--o| CHART : "is a play of"
  SCORE }o--o| COURSE : "or a play of"
  PLAYLIST }o--o{ SONG : "lists in order"
```

| Entity       | Is                                                                | Identity                          | Home  |
| ------------ | ----------------------------------------------------------------- | --------------------------------- | ----- |
| **Player**   | A DeadSync profile                                                | `Guid`                            | Files |
| **Favorite** | A heart on a chart, a pack or a series                            | Player, and chart hash or name    | Files |
| **Playlist** | Songs in order, in sections. Belongs to a player, or to everybody | Player or everybody, and name     | Files |
| **Score**    | One play of a chart or a course, passed or failed                 | Player, chart or course, and time | Files |

#### Discovery

How songs get here ([ADR-0009](0009-sources.md)).

```mermaid
erDiagram
  direction LR
  SOURCE["Source"]
  FIND["Find"]
  DOWNLOAD["Download"]
  PACK["Pack (Library)"]
  ORIGIN["Origin"]
  SOURCE ||--o{ FIND : offers
  FIND ||--o{ DOWNLOAD : "is fetched by"
  DOWNLOAD }o--|| PACK : fills
  SOURCE ||--o{ ORIGIN : "is named by"
  ORIGIN |o--|| PACK : "tells where from"
```

| Entity       | Is                                                     | Identity                | Home     |
| ------------ | ------------------------------------------------------ | ----------------------- | -------- |
| **Source**   | A place that offers songs, with its settings           | Number                  | Database |
| **Find**     | A pack or song that a source offers                    | Source and its ID there | Memory   |
| **Download** | A find on its way into the library                     | Number                  | Database |
| **Origin**   | Where a pack or song came from, and if it is all there | Pack or song            | Database |

#### Access

Who can do what ([ADR-0012](0012-users-and-rights.md)).

```mermaid
erDiagram
  direction LR
  USER["User"]
  KEY["Key"]
  SESSION["Session"]
  PLAYER["Player (Players)"]
  USER ||--o{ KEY : has
  USER ||--o{ SESSION : has
  USER |o--o| PLAYER : "can be"
```

| Entity      | Is                             | Identity | Home     |
| ----------- | ------------------------------ | -------- | -------- |
| **User**    | A person or agent, with a role | Number   | Database |
| **Key**     | Lets a program act as a user   | Number   | Database |
| **Session** | A login in a browser           | Number   | Database |

#### Changes

What users do and suggest.

```mermaid
erDiagram
  direction LR
  USER["User (Access)"]
  CHANGE["Change"]
  ITEM["Item"]
  LIBRARY["Pack, song or chart (Library)"]
  PLAYLIST["Playlist (Players)"]
  DOWNLOAD["Download (Discovery)"]
  REJECTION["Rejection"]
  PLAYER["Player (Players)"]
  USER ||--o{ CHANGE : makes
  CHANGE ||--|{ ITEM : has
  ITEM }o--o| LIBRARY : "is about"
  ITEM }o--o| PLAYLIST : "is about"
  CHANGE |o--o{ DOWNLOAD : starts
  CHANGE |o--o{ REJECTION : "leads to"
  REJECTION }o--o| PLAYER : "is for"
```

| Entity        | Is                                                                | Identity | Home     |
| ------------- | ----------------------------------------------------------------- | -------- | -------- |
| **Change**    | One action on songs or lists. A suggestion is a change that waits | Number   | Database |
| **Item**      | One pack, song, chart or list in a change, with its own state     | Number   | Database |
| **Rejection** | A chart or find that a player, or everybody, does not want        | Number   | Database |

#### For all of them

- The model covers all that the upstream formats can say
  ([ADR-0003](0003-upstream-formats-first.md)). Not every part has a feature from the start.
- **Files are the truth** for what has its home there. The database has only an index of it
  ([ADR-0021](0021-database-model.md)).
- What has its home in the database names songs by folder and charts by hash. So it survives
  when the index is built again.
- **Not entities:** a suggestion and the history are changes. Copies are songs that share a
  chart ([ADR-0020](0020-duplicates.md)). A preview is the notes and music of a song. A series
  is a text in `Pack.ini`. Settings and health belong to the program.

### How a change works

**One record for what a user does to songs and lists.**

- **Kinds:** add to a view, remove from a view, set favorites, edit a playlist, get a pack or
  song, choose the sync. Settings, users and sources are not changes. They are normal calls.
- **A change has** a kind, its songs, the user and key, the player, a reason, a state, and
  what was there before.
- **All kinds take the same four steps:**
  1. **Plan:** work out exactly what will be different. `dryRun` stops here.
  2. **Check:** a user without the right gets a waiting change, which is a suggestion. After
     an approval, the plan is made again.
  3. **Do:** write the files.
  4. **Record:** save the result for history and undo.
- **Undo is a new change** that puts back what was there before. A song that somebody has
  changed since then is left alone, and the answer names it. A download has no undo.
- **State is never calculated from changes.** Files and tables hold it. If all changes are
  lost, only history, suggestions and undo are gone.
- What happens in the game, or by hand in the folders, is read from the files. It is not a
  change.

## Alternatives considered

### Event sourcing: the changes are the truth

- The game and people edit the files too, so the changes would never be complete.

### Separate models for suggestions, history and undo

- Each has to describe the same actions, and they would come to differ.

### Goals and tags

- Etterna has goals for a chart, and osu! has tags. DeadSync has no format for them, and nothing
  here blocks them later.

### Notes on songs, and rules for what a player wants

- A rejection has a reason, a playlist can collect songs for beginners, and scores show the
  level of a player. That covers most of it. Both can be added later without changing the
  rest.

## Consequences

- A folder that is renamed is a new song. Hearts and scores stay, because they belong to
  charts.
