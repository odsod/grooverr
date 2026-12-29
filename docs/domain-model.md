# Domain model

The things in Grooverr and how they relate, as they are now. The reasons are in
[ADR-0019](adr/0019-domain-model.md).

## Subdomains

```mermaid
flowchart TB
  subgraph access["ACCESS: who can do what, and who did"]
    direction LR
    user["User"] ~~~ apikey["API key"] ~~~ session["Session"] ~~~ activity["Activity"]
  end
  subgraph discovery["DISCOVERY: how songs get here"]
    direction LR
    indexer["Indexer"] ~~~ release["Release"] ~~~ ranking["Ranking"] ~~~ download["Download"] ~~~ origin["Origin"]
  end
  subgraph players["PLAYERS: what someone likes and plays"]
    direction LR
    player["Player"] ~~~ favorite["Favorite"] ~~~ playlist["Playlist"] ~~~ score["Score"]
  end
  subgraph catalog["CATALOG: what we have, and what the game shows"]
    direction LR
    library["Library"] ~~~ series["Series"] ~~~ pack["Pack"] ~~~ song["Song"] ~~~ steps["Steps"] ~~~ chart["Chart"] ~~~ course["Course"] ~~~ projection["Projection"] ~~~ sync["Sync choice"]
  end
  access -- "a user can be a player" --> players
  players -- "likes and plays" --> catalog
  discovery -- "brings songs" --> catalog
  discovery -- "asked for by a user" --> access
  classDef files fill:#dbeafe,stroke:#2563eb,color:#111
  classDef db fill:#fef3c7,stroke:#d97706,color:#111
  classDef memory fill:#f3f4f6,stroke:#6b7280,color:#111
  class series,pack,song,steps,chart,course,projection,player,favorite,playlist,score files
  class library,sync,indexer,download,origin,user,apikey,session,activity db
  class release,ranking memory
```

**Blue** lives in files, **yellow** in the database, and **grey** only in memory.

An arrow means "knows about". A suggestion is a playlist
([ADR-0019](adr/0019-domain-model.md#suggestions-are-playlists)).

One diagram for each subdomain. A name with a subdomain in brackets belongs to that one.

## Catalog

What we have, and what the game shows.

```mermaid
erDiagram
  direction LR
  LIBRARY["Library"]
  SERIES["Series"]
  PACK["Pack"]
  SONG["Song"]
  PROJECTION["Projection"]
  STEPS["Steps"]
  CHART["Chart"]
  COURSE["Course"]
  SYNC["Sync choice"]
  LIBRARY }|--o{ PACK : "has the files of"
  SERIES |o--o{ PACK : groups
  PACK ||--o{ SONG : contains
  PROJECTION }o--o{ SONG : shows
  SONG ||--o{ STEPS : has
  STEPS }o--|| CHART : "are the same as"
  COURSE }o--o{ SONG : "plays in a row"
  SONG ||--o| SYNC : "can have"
  PACK ||--o| SYNC : "can have"
```

| Entity          | Is                                                                                                                                                                                       | Identity                             | Home                                 |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------ | ------------------------------------ |
| **Library**     | A folder on the server with original packs. All together are the catalog                                                                                                                 | Its full path                        | Database                             |
| **Series**      | Packs that belong together, such as the yearly packs of one maker. Exists as long as a pack names it, or is in its folder                                                                | Its name                             | Files                                |
| **Pack**        | A folder of songs, as published                                                                                                                                                          | Folder name                          | Files                                |
| **Song**        | A folder in one pack                                                                                                                                                                     | Pack and song folder                 | Files                                |
| **Chart**       | Steps known by their hash. What a player chooses, likes and plays. The same steps in several songs are one chart                                                                         | Hash of the steps                    | Files                                |
| **Steps**       | A chart as one song has it: difficulty, level, credit, description, chart name, and notes timed to the music of that song                                                                | Song and position in it              | Files                                |
| **Course**      | Songs played in a row, with rules such as lives. An entry names a song, or a way to pick one, such as at random                                                                          | Path of its `.crs` file              | Files                                |
| **Projection**  | A folder of songs that a game reads, chosen by a filter. The songs are links to the originals. A game can also read the originals itself ([ADR-0004](adr/0004-packs-and-projections.md)) | Name of the folder, such as `arcade` | Files. The filter and sync: database |
| **Sync choice** | What a person says about the sync of a song or a whole pack ([ADR-0010](adr/0010-sync-correction.md))                                                                                    | Song or pack                         | Database                             |

## Players

What a person likes and plays.

```mermaid
erDiagram
  direction LR
  PLAYER["Player"]
  FAVORITE["Favorite"]
  PLAYLIST["Playlist"]
  SCORE["Score"]
  CHART["Chart (Catalog)"]
  PACK["Pack or series (Catalog)"]
  COURSE["Course (Catalog)"]
  SONG["Song (Catalog)"]
  PLAYER ||--o{ FAVORITE : has
  PLAYER |o--o{ PLAYLIST : has
  PLAYER ||--o{ SCORE : has
  FAVORITE }o--o{ CHART : "marks"
  FAVORITE }o--o| PACK : "or marks"
  SCORE }o--o{ CHART : "is a play of"
  SCORE }o--o| COURSE : "or a play of"
  PLAYLIST }o--o{ SONG : "lists in order"
```

| Entity       | Is                                                                | Identity                          | Home  |
| ------------ | ----------------------------------------------------------------- | --------------------------------- | ----- |
| **Player**   | A DeadSync profile                                                | `Guid`                            | Files |
| **Favorite** | A heart on a chart, a pack or a series                            | Player, and chart, pack or series | Files |
| **Playlist** | Songs in order, in sections. Belongs to a player, or to everybody | Player or everybody, and name     | Files |
| **Score**    | One play of a chart or a course, passed or failed                 | Player, chart or course, and time | Files |

## Discovery

How songs get here ([ADR-0009](adr/0009-indexers.md)), and what is good
([ADR-0030](adr/0030-rankings.md)).

```mermaid
erDiagram
  direction LR
  INDEXER["Indexer"]
  RELEASE["Release"]
  RANKING["Ranking"]
  RANKING_ENTRY["Ranking entry"]
  DOWNLOAD["Download"]
  PACK["Pack (Catalog)"]
  ORIGIN["Origin"]
  INDEXER ||--o{ RELEASE : offers
  INDEXER ||--o{ RANKING : publishes
  RANKING ||--o{ RANKING_ENTRY : "has in order"
  RANKING_ENTRY }o--o{ RELEASE : "can be got as"
  RANKING_ENTRY }o--o| PACK : "can be"
  RELEASE |o--o{ DOWNLOAD : "is fetched by"
  DOWNLOAD }o--o{ PACK : fills
  USER["User (Access)"]
  USER ||--o{ DOWNLOAD : "asks for"
  ORIGIN |o--|| PACK : "tells where from"
```

| Entity            | Is                                                                                               | Identity                 | Home     |
| ----------------- | ------------------------------------------------------------------------------------------------ | ------------------------ | -------- |
| **Indexer**       | A site that offers songs or says what is good, on or off                                         | ID                       | Database |
| **Release**       | A pack or song that an indexer offers                                                            | Indexer and its ID there | Memory   |
| **Ranking**       | A list that a site publishes, such as popular packs or an event                                  | Indexer and its ID there | Memory   |
| **Ranking entry** | One line in it: a pack, song, chart or step artist. A song or chart of the catalog is linked too | Ranking and its ID there | Memory   |
| **Download**      | A release, link or uploaded file on its way into the catalog                                     | Number                   | Database |
| **Origin**        | The page on the web that a pack or song came from, and if it is all there                        | Pack or song             | Database |

## Access

Who can do what, and who did ([ADR-0012](adr/0012-users-and-rights.md)).

```mermaid
erDiagram
  direction LR
  USER["User"]
  APIKEY["API key"]
  SESSION["Session"]
  ACTIVITY["Activity"]
  PLAYER["Player (Players)"]
  USER ||--o{ APIKEY : has
  USER ||--o{ SESSION : has
  USER ||--o{ ACTIVITY : does
  APIKEY |o--o{ ACTIVITY : "is used for"
  USER |o--o| PLAYER : "can be"
```

| Entity       | Is                                                                 | Identity                | Home     |
| ------------ | ------------------------------------------------------------------ | ----------------------- | -------- |
| **User**     | A person or agent, with a role that only an Admin can change       | The name to log in with | Database |
| **API key**  | Lets a program act as a user                                       | ID                      | Database |
| **Session**  | A login in a browser                                               | Number                  | Database |
| **Activity** | What a user did, when, and all that it changed. Not the old values | Number                  | Database |
