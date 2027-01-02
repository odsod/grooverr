---
status: accepted
date: 2027-01-01
---

# ADR-0046: Players of sites

## Context

- Sites such as ArrowCloud know who played what, and when. A player can have years of plays there that no file of the game has.
- The same lists say what other people play, such as a player that somebody watches on a stream. That is a good way to find songs.
- The game sends its plays to such a site itself. So one play can be in a file of the game and on the site, with no ID that joins them.
- [ADR-0042](0042-numbers-of-sites.md) did not let Grooverr save anything about the players of a site.

## Decision

**What a site knows about a person is a `SiteProfile`, a resource below its site, `sites/{id}/profiles/{id}`, as a release is.** One resource serves both uses, because both need the
same thing: the plays of one person on one site.

### What may be saved

- **Grooverr can save what a site shows publicly about a player.** It runs on the server of its user, and publishes nothing.
- **It reads only the players that a user chose.** A site has thousands, each list is large, and nobody needs the rest. A list of plays that is only counted still
  leaves no player behind ([ADR-0037](0037-one-catalogue.md#plays-of-a-chart)).
- **It never takes the login key of a player.** A key can also send scores, and the files with them are never opened ([ADR-0005](0005-player-data.md)).
- **What nobody chooses any more is deleted,** and so is what is gone from the site.

### The resource

- **`SiteProfile` has what all such sites know:** the name, the address of the page, the country, the number of plays and when it received the last one. The ID is that of the site,
  because a name can change and then belong to somebody else. A number that only one site has gets the name of that site ([ADR-0042](0042-numbers-of-sites.md)).
- **Nobody makes or deletes one.** They are on the site, whether Grooverr reads them or not.
- **To find one is ListSiteProfiles with `search("name")`.** It asks the site, as ListReleases does, and saves nothing. Without `search()` the list has those that Grooverr reads.
- **The API is general, and the code is not.** A new site adds its reader and `PROFILES` to `Site.provides`. ArrowCloud is the first.
- **Nobody joins one person across sites.** A person on two sites has two profiles there, and a Player here joins them.

### What they played

- **A play is a resource too, `sites/{id}/profiles/{id}/plays/{id}`,** to read only. So Discover and agents can say who played what, when and how well.
- **`SitePlay` is what a site recorded, and `Play` is what a player here danced.** For a linked player, both are there: we make the `Play` from the file of the game and from
  what the sites say.
- **A play without a result is there,** because it still says what somebody danced.
- **It names the song in the library, and the song in the catalogue to get.** So SitePlay comes after PublicationSong in the order, far from SiteProfile.

### Two ways to choose one

|                  | My scores                                        | Discover                                                 |
| ---------------- | ------------------------------------------------ | -------------------------------------------------------- |
| **Field**        | `Player.site_profiles`, at most one of each site | `SiteProfile.monitored`                                  |
| **Who can**      | As UpdatePlayer: your own player, or an Editor   | An Editor, because it is for everybody                   |
| **What it does** | They become plays of the player                  | Discover shows what they play, and can be filtered by it |

- **`monitored` is the word of [Sonarr](../research/sonarr.md)** for what it keeps watching. It is one list for the whole server, as all of Discover is.
- **A player refers to a player of a site, so Site and SiteProfile come before Player** in the order of [ADR-0022](0022-api-schema.md#order). A site refers to nothing, so
  nothing else moves.

### One dance is one play

- **What the game and sites have of one dance is one `Play`.** So lists, filters and PlayerStats need no second kind. How the records are matched, what a deleted play does, and which time and ID it has:
  [ADR-0048](0048-one-play-from-several-records.md).
- **Grooverr writes no score file.** The files belong to the game ([ADR-0005](0005-player-data.md)). So the game does not show what came from a site.

### The catalogue

- **ListPublications and ListPublicationSongs get `played_by("sites/.../profiles/...")`,** the function that ListCharts has for our own players. `played_by("sites/-/profiles/-")` is all that are
  monitored.
- Without an order, what a site received last comes first, as `has_song()` has an order of its own.
- A chart that is in no known pack shows only in the list of plays. The catalogue has no place for it.

### Reading

- **The worker of the site reads its players too** ([ADR-0028](0028-background-work.md)), one page at a time, with the same wait after a failure. A site that is off reads nobody.
- **Each player is read once a day,** after RefreshSiteProfile, and when somebody chooses them.
- **The newest plays come first.** So the first page is useful at once.
- **A reading goes back to the end of the last complete one,** and not to the first play that it knows. A reading that stopped halfway has saved new plays, and older ones are still
  missing behind them.
- **The next page is saved,** so each reading goes on where it stopped, also after a new start. New plays move the others down, so a page can have some twice, and none are left out.
- **It works without the catalogue too** ([ADR-0018](0018-deployment.md)): a home that wants no catalogue can still have its plays.
- **The number of plays that the site says is the check.** If it differs from what we have, something was deleted there, and all is read again, at most once a week.
- **The state is that of the player of the site:** `INITIALIZING` until all was read once, `UPDATING`, `ACTIVE`, or `FAILED` if the site does not have them any more. That the site is down is a fact of the
  site.
- **If an Admin turns the site off,** the plays of our players stay, because they are their history. The catalogue does not use the site any more.

### In the database

- The link, `monitored`, the plays of players of sites and the deleted plays are in lasting tables ([ADR-0021](0021-database-model.md)). No file says them.
- **Plays are saved once for each player of a site,** also if two things need them. A play names its chart by the hash.

## Alternatives considered

### An account of ArrowCloud on each player

- The smallest thing that imports plays. But Discover would need a second resource, a second reader and a second table for the same plays.

### Names with the site, such as `ArrowCloudUser`

- It says exactly what it is, and [ADR-0042](0042-numbers-of-sites.md) does so for numbers. But a number differs from site to site, and a player does not: all that we looked at have
  a name, plays, and a chart and a time for each. [BoogieStats](../research/boogiestats.md) even has the same chart hash and judgments.

### The login of the site, as the game does it

- It proves that the account is yours. But nothing that we read needs it, and the key can send scores.

### The name as the link

- A person knows their name and not an ID. But a name can change hands, and then the link would be to somebody else. The search gives the ID.

### A list for each user

- People in one home can like different players. But a filter can name one player, so it matters only for all of them together. It can come later as a resource of its own.

### Plays only in the database

- One resource less, and no play is in the API twice. But then Discover could name the songs, and not who played them or when.

### Write the plays of a site as files of the game

- The game would show them too. But it breaks the rule that only the game writes scores, and a mistake could not be told from a real play.

### Only the best score of each chart

- Much less to read. But a history, a line from day to day and the count of plays need all of them.

## Consequences

- Without the database, the links and the plays from sites are gone until somebody links again. The plays of the game stay.
- Anybody can link any player of a site. It changes only what Grooverr shows for that player.
- The first reading of somebody who plays a lot is many large pages.
- A site that changes its API stops this, and nothing else.
