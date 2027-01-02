---
status: accepted
date: 2026-12-29
---

# ADR-0033: Places and patterns of the web page

## Context

- The API has many resources. A page for each would show how Grooverr is built, and not what a person wants to do.
- Most people have one player and one level that they dance. Some have more of each.
- A person knows how the song wheel of the game works, and how a music app works.
- The page is made for a computer and must work on a phone, where little fits ([ADR-0015](0015-web-stack.md)).
- We tried several forms with real libraries in a clickable version. This is what stayed.

## Decision

**Four places, named after what a person looks for. All of them use the same few patterns.**

```mermaid
flowchart LR
  library["<b>Library</b><br/>what is there"]
  picks["<b>Picks</b><br/>what somebody chose"]
  scores["<b>Scores</b><br/>how it went"]
  discover["<b>Discover</b><br/>what can be added"]
  discover -- get --> library
  library -- heart, add --> picks
  picks -- dance --> scores
```

- They are at the top on a computer, and at the bottom on a phone. Settings are in the menu of the user.
- **The first start is before the places,** as the login is: one thing to do on each page ([ADR-0056](0056-games-and-song-folders.md#the-first-start)).
- **The start page is Library.** The logo leads to the start page.

### The places

| Place        | Shows                                                                                                             | Choice beside the title |
| ------------ | ----------------------------------------------------------------------------------------------------------------- | ----------------------- |
| **Library**  | Series, their packs, and the songs of the open pack, all in one list                                              |                         |
| **Picks**    | The hearts, playlists and courses of a player, with the playlists for everybody                                   | The player              |
| **Scores**   | The plays of a player, what got better, and how many were passed and how well at each level, from day to day      | The player              |
| **Discover** | Packs, songs, events and step artists of the [catalogue](0037-one-catalogue.md). A search finds what any site has |                         |

- **A series is a line that divides the packs.** It folds, as on the wheel. Only one pack is open at a time.
- **Hearts are not a playlist.** They are on charts and packs and not on songs, and nobody names, orders or deletes them. Picks shows those on charts. The filter "Hearts" in Library finds both.
- **A playlist is songs to choose from. A course is songs played in a row,** and belongs to everybody.
- **There is no place for players.** A player is a choice, because people look for lists and scores, and mostly for their own.
- **A player of a site is something to discover,** so they have a tab in Discover ([ADR-0046](0046-players-of-sites.md)). Below them is what they played last, each play with its way into the library. A press on a player shows the songs that they played, the last played first. "Watch" keeps
  somebody in the tab, and the tab is there also while nobody is watched, because this is where it starts.
- **Who you are on a site is in Settings,** on the page of your account. An Admin links the others on the page for people. A name can belong to several people, so the page shows the
  number of plays, the last one and a link to the page of each, and a person chooses.
- **A play that only a site has says "received".** Its time is not in the column for the time of a play, because nobody knows when it was danced ([ADR-0048](0048-one-play-from-several-records.md)).

### The normal case fills the page, and the special case is one press away

- The person's own player is what shows first. **A quiet menu beside the title** chooses another. It gets a line
  around it when it leaves something out or shows somebody else, and is not there if there is nothing to choose.
- The menu for the player is there for those who can change the lists of others. A Member sees only their own. This hides nothing: a Member can
  read all ([ADR-0012](0012-users-and-rights.md)), and a link to the list of another works.
- **Singles or doubles is one choice for all songs,** in Library and Picks, as the game asks before its songs show. A level means something
  else in doubles, so a row never mixes them. The browser keeps the last choice.
- **A button with several ways does the usual one, and has the others in a menu beside it.** So "Get" takes the default site.
- Nothing asks a question that has a good answer already, such as from which site a pack comes.

### Search is a mode

- One field, and a button that opens the filters without any words. Library and Discover work the same.
- **What it finds has tabs by type,** with how many there are. "All" shows the first few of each, and "View all" is the same as the tab.
- **Tabs, filters and order are three controls.** A tab chooses the kind. A filter leaves something out, and shows as a label that one press takes away. The order never changes how
  many there are.
- **A filter that a kind does not have hides the tab of that kind.** An event or a step artist that is open is a filter for packs, too.
- **An empty list names the filter that caused it,** and has a button to take it away.
- **Discover opens on "All", which shows what is going on:** the active events, then the packs, the songs and the step artists that people play most, also those that the library has.
- **Above them is a row with the kinds of packs,** such as `technical` and `stream`. A press opens the packs with that tag, which is the same filter as in the area
  with all filters. It has only the words that most packs have, and it goes away with the first search or filter. On a phone it is one line that scrolls.
- **Only active events are cards:** those that are on now, those that come, and those of this year without dates that people play. There are at most four, and without one there is no row.
  A card is for something to take part in. **All else is a table,** because a person compares it.
- **Events and step artists have columns with the numbers of their packs,** and orders by them. A narrow row has the most important ones below the name.
- **A song that is in several packs shows once,** with the pack that people play most. Its details name the others. With a filter that leaves out packs, it shows for each.
- **Charts have only their own tab.** In "All" they would be the same songs again. The tab is a table to compare and sort them.
- **The same words find the same in each list,** and what fits best comes first ([ADR-0055](0055-search.md)).
- Library and Discover search apart, because one searches the library and one the catalogue. A search in Library ends with a link to the same
  search in Discover.

### One song looks the same everywhere

- **A row is a song, with all its levels.** Only the table of charts has a row for each level.
- **What is open shows in one panel,** at the side on a computer and below the list on a phone. The list stays. On a phone it
  starts small, and "More" shows the rest.
- **Preview, heart and plus are always together there.** The heart is one press, for the open level. The plus opens a list of playlists and
  courses. A playlist gets the song, and a course gets the open level.
- **The arrows are a column beside the page, in the same rows.** Their speed and delay are as high as the tools of the page, and the arrows start
  and end beside the list and the open song. On a phone they cover the page.
- **A preview plays in a bar at the bottom,** and goes on while the person opens other pages. While it plays, one press on another song plays
  that one, with the same difficulty. The bar also goes to the next and the previous song of its list, and the page then opens that song.

### One pack looks the same everywhere

- **One row for a pack in Library and in all of Discover,** with all that is known and fits: its event, tags, step artists, songs, levels, plays, players and year. A person chooses which columns show ([ADR-0047](0047-tables.md)). A narrow row says less, and the open pack says the rest.
- **In Library, a pack has its heart in its row,** as a chart has. What concerns the whole pack or song, such as to correct, restore or delete it, is in a menu when it is open. A person sees in it only what they can do.
- **Library shows what the catalogue knows,** but its own number of songs and levels win. Its plays are those of the players of this server. Of the sites it has only the players of this week, so that nobody takes one number of plays for the other.
- **An event is a badge in color,** stronger while it is on. A press opens it.
- **A range of levels is gray, exact levels have their color.** So nobody takes a guess for a fact.
- **"Get" on a song gets its pack,** because most people want whole packs. "Only this song" is in the menu.

### Many songs at once

- **"Select" in the heading of a table of songs or charts gives each row a box.** A press on a row then selects it, and opens nothing. The box in the heading takes all, also those that
  are not loaded yet. So "the whole pack" and "all that a filter finds" need nothing of their own.
- **A bar below the list says how many, and what can be done with them.** A new action for many goes there, and not in a menu of a pack or a search.
- **A playlist takes songs. A heart and a course take levels.** So with songs selected, these two ask for the levels: one difficulty for all, and a menu for each song. A heart has "All levels" too. A course is chosen first. A
  selected chart is a level already, so nothing asks.
  - A song without the difficulty gets the next easier one, or else its easiest, and says so.
  - The first choice is the difficulty that is open, or else Hard. With a filter for levels, it is a level that fits.
- **The heart in the bar is full if all that is selected has one,** and a press then takes them away. For a song, one chart with a heart is enough, as in the game.
- **The selection belongs to its table.** Another tab, filter or pack starts an empty one.
- At most 1,000, which is what one call of the API takes. With more, the box for all is closed and says to filter further.
- It is only in Library. Discover has songs that nobody has yet, and Picks has tools of its own to edit a list.

### One user looks the same everywhere

- **Who did or owns something shows with an avatar and a name,** such as in the downloads, the activity and the list of people. The name is the one to show, or else the one to log in with.
- **The avatar is the first letter on a color.** The color comes from the name to log in with, which never changes. So it needs no upload, and nothing in the API.
- A player is not a user. They keep their own menu, because lists and scores belong to them.

### Changes

- **There is no undo.** Who can take back one change expects to take back all, and the game and other people change the files too ([ADR-0019](0019-domain-model.md#changes-that-can-be-taken-back)).
  - A small change happens at once. To take it back, a person makes the opposite change.
  - What is hard to make again asks first, such as a delete.
  - The files of a pack or a song have "Restore original", at any time.
- **A change shows at once,** before the server has answered. If it fails, the old state comes back with the reason.
- **Changes happen in the order in which a person makes them,** each on top of the one before. So a page shows a change before the next press, and
  the calls go one after the other. If somebody else changed the same list meanwhile, the change is refused, and the page shows the list as it is now.
- **The main thing of a page stays for a role that cannot do it,** such as "Get" in Discover. It cannot be pressed, and the page says who can. People come for it, so they
  must know whom to ask.
- **What is read-only has no tools to edit it,** also for an Admin. A heart that is there shows, and cannot be pressed. In place of "Get" is a link to the site ([ADR-0056](0056-games-and-song-folders.md#read-only)).
- **Tools to edit are not there for a role that cannot use them,** such as "Edit" on a course, and "Order series". They would only be in the way, and a phone does not show why
  a button is closed. Who opens such a page by its link reads there who can.
- **The button is the progress.** "Get" becomes how much has come, then the way to it in the library, or "Try again".
- A pack that is downloaded can go on a playlist at once, because people play from their lists.

### Addresses

- The address holds the place, the words, the filters, the choice and what is open. What somebody folds stays in their browser.
- The chosen player goes along from Picks to Scores. A new visit starts with the person's own.

## Alternatives considered

### A place for each kind: Packs, Songs, Charts, Playlists, Courses, Players

- Easy to explain. But it is too many for a phone, and one song would be in four of them.

### A place for the player, with their lists and scores

- All about a person on one page. But hearts and playlists would then have two homes, and what people use most would be behind a name.

### A switch between packs and charts in Library

- It gives a table for experts the same weight as what all people use.

### A page for each pack

- A person loses their place in the list each time.

### One search for the library and all sites

- Each search would wait for the slowest site, and mix what is there with what is not.

### A line "Put on a playlist" in the menu of a pack, and a button for all that a filter finds

- Fewer presses for a whole pack. But each is a special case of "these songs", and hearts and courses would each need the same again.

### A picture that each user uploads, or a profile of a user in the API

- A picture is nicer than a letter. But it needs a place for the file, and a way to change it. It can come later as a field of `User`, and only the avatar changes.
- A `users/{id}/profile` would have only the name, which `User` has already, with the same rights. And a profile is the folder of a player in the game.

### A start page with news and numbers

- Each person would pass it on the way to the library. It can come later, and only the start page changes.

## Consequences

- A new kind of thing goes into one of the four places. A fifth place needs a reason, because a phone has room for five at most.
- A change of a pattern changes all places at once.
- The names of the places are only in the page. The API keeps `Playlist`, `Course`, `Favorite` and `Release`.
- A song that was taken off a list by mistake comes back at the end, and a person moves it to its old place.
