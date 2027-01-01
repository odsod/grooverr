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
    indexer["Indexer"] ~~~ indexerplayer["Player of a site"] ~~~ indexerplay["Play on a site"] ~~~ release["Release"] ~~~ publication["Publication"] ~~~ download["Download"] ~~~ origin["Origin"] ~~~ job["Job"]
  end
  subgraph players["PLAYERS: what someone likes and plays"]
    direction LR
    player["Player"] ~~~ favorite["Favorite"] ~~~ playlist["Playlist"] ~~~ play["Play"]
  end
  subgraph library["LIBRARY: what we have"]
    direction LR
    series["Series"] ~~~ pack["Pack"] ~~~ song["Song"] ~~~ steps["Steps"] ~~~ chart["Chart"] ~~~ course["Course"]
  end
  access -- "a user can be a player" --> players
  players -- "likes and plays" --> library
  players -- "can be on a site" --> discovery
  discovery -- "brings songs" --> library
  discovery -- "asked for by a user" --> access
  classDef files fill:#dbeafe,stroke:#2563eb,color:#111
  classDef db fill:#fef3c7,stroke:#d97706,color:#111
  class series,pack,song,steps,chart,course,player,favorite,playlist,play files
  class indexer,indexerplayer,indexerplay,release,publication,download,origin,job,user,apikey,session,activity db
```

**Blue** lives in files, and **yellow** in the database.

An arrow means "knows about". A suggestion is a playlist
([ADR-0019](adr/0019-domain-model.md#suggestions-are-playlists)).

One diagram for each subdomain. A name with a subdomain in brackets belongs to that one.

## Library

What we have, in one folder on the server. The game reads the same files.

```mermaid
erDiagram
  direction LR
  SERIES["Series"]
  PACK["Pack"]
  SONG["Song"]
  STEPS["Steps"]
  CHART["Chart"]
  COURSE["Course"]
  SERIES |o--o{ PACK : groups
  PACK ||--o{ SONG : contains
  SONG ||--o{ STEPS : has
  STEPS }o--|| CHART : "are the same as"
  COURSE }o--o{ SONG : "plays in a row"
```

| Entity     | Is                                                                                                                        | Identity                | Home  |
| ---------- | ------------------------------------------------------------------------------------------------------------------------- | ----------------------- | ----- |
| **Series** | Packs that belong together, such as the yearly packs of one maker. Exists as long as a pack names it, or is in its folder | Its name                | Files |
| **Pack**   | A folder of songs, as its maker published it. A user can correct it                                                       | Folder name             | Files |
| **Song**   | A folder in one pack                                                                                                      | Pack and song folder    | Files |
| **Chart**  | Steps known by their hash. What a player chooses, likes and plays. The same steps in several songs are one chart          | Hash of the steps       | Files |
| **Steps**  | A chart as one song has it: difficulty, level, credit, description, chart name, and notes timed to the music of that song | Song and position in it | Files |
| **Course** | Songs played in a row, with rules such as lives. An entry names a song, or a way to pick one, such as at random           | Path of its `.crs` file | Files |

## Players

What a person likes and plays.

```mermaid
erDiagram
  direction LR
  PLAYER["Player"]
  FAVORITE["Favorite"]
  PLAYLIST["Playlist"]
  PLAY["Play"]
  CHART["Chart (Library)"]
  PACK["Pack or series (Library)"]
  COURSE["Course (Library)"]
  SONG["Song (Library)"]
  SITEPLAYER["Player of a site (Discovery)"]
  PLAYER ||--o{ FAVORITE : has
  PLAYER |o--o{ PLAYLIST : has
  PLAYER ||--o{ PLAY : has
  FAVORITE }o--o{ CHART : "marks"
  FAVORITE }o--o| PACK : "or marks"
  PLAY }o--o{ CHART : "is a play of"
  PLAY }o--o| COURSE : "or a play of"
  PLAYLIST }o--o{ SONG : "lists in order"
  PLAYER }o--o{ SITEPLAYER : "is also"
```

| Entity       | Is                                                                                                                                                                               | Identity                          | Home                                             |
| ------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------- | ------------------------------------------------ |
| **Player**   | A DeadSync profile                                                                                                                                                               | `Guid`                            | Files                                            |
| **Favorite** | A heart on a chart, a pack or a series                                                                                                                                           | Player, and chart, pack or series | Files                                            |
| **Playlist** | Songs in order, in sections. Belongs to a player, or to everybody                                                                                                                | Player or everybody, and name     | Files                                            |
| **Play**     | One time that a player danced a chart or a course, passed or failed, with its scores. From the game, from sites, or both ([ADR-0048](adr/0048-one-play-from-several-records.md)) | Player, chart or course, and time | Files, and the database for what only a site has |

## Discovery

How songs get here ([ADR-0009](adr/0009-indexers.md)), what is good
([ADR-0042](adr/0042-numbers-of-sites.md)), the catalogue of both ([ADR-0037](adr/0037-one-catalogue.md)), and what
Grooverr did by itself to find them ([ADR-0050](adr/0050-jobs.md)).

```mermaid
erDiagram
  direction LR
  INDEXER["Indexer"]
  RELEASE["Release"]
  PUBLICATION["Publication"]
  DOWNLOAD["Download"]
  PACK["Pack (Library)"]
  ORIGIN["Origin"]
  SITEPLAYER["Player of a site"]
  SITEPLAY["Play on a site"]
  JOB["Job"]
  LIBRARY["The library (Library)"]
  INDEXER ||--o{ RELEASE : offers
  INDEXER ||--o{ SITEPLAYER : knows
  SITEPLAYER ||--o{ SITEPLAY : has
  SITEPLAY }o--o{ PUBLICATION : "is of a song of"
  PUBLICATION ||--|{ RELEASE : "can be got as"
  PUBLICATION |o--o| PACK : "can be"
  RELEASE |o--o{ DOWNLOAD : "is fetched by"
  DOWNLOAD }o--o{ PACK : fills
  USER["User (Access)"]
  USER ||--o{ DOWNLOAD : "asks for"
  ORIGIN |o--|| PACK : "tells where from"
  RELEASE |o--o{ ORIGIN : "is named by"
  JOB }o--o| INDEXER : "reads"
  JOB }o--o| LIBRARY : "or reads"
```

| Entity               | Is                                                                                                                                  | Identity                          | Home     |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------------------- | --------------------------------- | -------- |
| **Indexer**          | A site that offers songs or says what is good, on or off                                                                            | ID                                | Database |
| **Player of a site** | A person on a site, such as ArrowCloud. Read only if a user chose them                                                              | Indexer and its ID there          | Database |
| **Play on a site**   | One play of a chart by a player of a site, as the site lists it. For a linked player, one with a result is also in a play of theirs | Player of a site and its ID there | Database |
| **Release**          | A pack or song that an indexer offers                                                                                               | Indexer and its ID there          | Database |
| **Publication**      | A pack as its makers published it, joined from all sites                                                                            | Its name                          | Database |
| **Download**         | A release, link or uploaded file on its way into the library                                                                        | Number                            | Database |
| **Origin**           | The release or page that a pack or song came from, and if it is all there                                                           | Pack or song                      | Database |
| **Job**              | Work that Grooverr did or does by itself, and what came of it. A log, and not a queue                                               | Number                            | Database |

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
