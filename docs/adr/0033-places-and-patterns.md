# ADR-0033: Places and patterns of the web page

## Status

Accepted

## Date

2026-12-29

## Context

- The API has many resources. A page for each would show how Grooverr is built, and not what a person wants to do.
- Most people have one folder, one player and one level that they dance. Some have more of each.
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
- **The start page is Library.** The logo leads to the start page.

### The places

| Place        | Shows                                                                                  | Choice beside the title |
| ------------ | -------------------------------------------------------------------------------------- | ----------------------- |
| **Library**  | Series, their packs, and the songs of the open pack, all in one list                   | All folders, or one     |
| **Picks**    | The hearts, playlists and courses of a player, with the playlists for everybody        | The player              |
| **Scores**   | The plays of a player, what got better, and how many were passed at each level         | The player              |
| **Discover** | Popular packs, new packs and events that the library lacks. A search goes to all sites | All sites, or one       |

- **A series is a line that divides the packs.** It folds, as on the wheel. Only one pack is open at a time.
- **Hearts are not a playlist.** They are charts and not songs, and nobody names, orders or deletes them.
- **A playlist is songs to choose from. A course is songs played in a row,** and belongs to everybody.
- **There is no place for players.** A player is a choice, because people look for lists and scores, and mostly for their own.

### The normal case fills the page, and the special case is one press away

- All folders, all sites and the person's own player are what shows first. **A quiet menu beside the title** chooses another. It gets a line
  around it when it leaves something out or shows somebody else, and is not there if there is nothing to choose.
- The menu for the player is there for those who can change the lists of others. A Member sees only their own. This hides nothing: a Member can
  read all ([ADR-0012](0012-users-and-rights.md)), and a link to the list of another works.
- **Singles or doubles is one choice for all songs,** in Library and Picks, as the game asks before its songs show. A level means something
  else in doubles, so a row never mixes them. The browser keeps the last choice.
- **A button with several ways does the usual one, and has the others in a menu beside it.** So "Get" takes the default site.
- Nothing asks a question that has a good answer already, such as into which folder a download goes.

### Search is a mode

- One field, and a button that opens the filters without any words.
- **What it finds has tabs by type,** with how many there are. "All" shows the first few of each, and "View all" is the same as the tab.
- **Charts have only their own tab.** In "All" they would be the same songs again. The tab is a table to compare and sort them.
- Library and Discover search apart, because sites are slow and the library is not. A search in Library ends with a link to the same search in
  Discover.

### One song looks the same everywhere

- **A row is a song, with all its levels.** Only the table of charts has a row for each level.
- **What is open shows in one panel,** at the side on a computer and below the list on a phone. The list stays. On a phone it
  starts small, and "More" shows the rest.
- **Preview, heart and plus are always together there.** The heart is one press, for the open level. The plus opens a list of playlists and
  courses. A playlist gets the song, and a course gets the open level.
- **A preview plays in a bar at the bottom,** and goes on while the person opens other pages.

### Changes

- **Do it, and offer an undo.** A question comes only before what cannot be taken back.
- **A change shows at once,** before the server has answered. If it fails, the old state comes back with the reason.
- **A button that a role does not allow stays,** cannot be pressed, and the page says who can.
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

### Folders as the top level in Library

- It shows where files are, and most people have one folder. A pack that is in two folders would be there twice.

### One search for the library and all sites

- Each search would wait for the slowest site, and mix what is there with what is not.

### A start page with news and numbers

- Each person would pass it on the way to the library. It can come later, and only the start page changes.

## Consequences

- A new kind of thing goes into one of the four places. A fifth place needs a reason, because a phone has room for five at most.
- A change of a pattern changes all places at once.
- The names of the places are only in the page. The API keeps `Playlist`, `Course`, `Favorite` and `Release`.
- An undo of a delete does not exist in the API, so a delete asks first.
