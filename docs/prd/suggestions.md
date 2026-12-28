# PRD: Suggestions

- Status: Draft
- Updated: 2026-12-28
- Design: [ADR-0012](../adr/0012-users-and-rights.md),
  [ADR-0013](../adr/0013-api.md)

## Problem

- There are more songs than a player can try. Someone who knows their taste, a friend
  or an agent, can find the good ones.
- A player wants to decide what gets into their lists and into the game.
- A bad suggestion that comes back again and again is worse than none.

## Behavior

- A user without the right to do something does it anyway → it becomes a suggestion,
  and the page says who can approve it.
- A suggestion can be: get a pack or song, add songs to the game or remove them,
  change a favorite, or change a playlist.
- A suggestion shows who made it, for which player, and the reason if there is one.
- Several songs in one suggestion → each can be approved or rejected alone.
- Approve → everything needed is done: the download, adding it to the game, and the
  playlist that the suggestion names.
- Reject → it leaves the list. A reason is optional, and the one who suggested it can
  read it.
- Suggest a song that was rejected for that player → it is refused, with the earlier
  reason. This also counts for its copies in other packs. For another player it works.
- A rejected song can be allowed again.
- Undo → takes back an approval, except the download.

### When something fails

- The download fails after an approval → the suggestion stays approved, and the queue
  shows the problem.
- The song is gone from its source → the suggestion says so, and can be rejected.
- Two people decide at the same time → the first decision counts, and the second
  person sees it.

## Acceptance criteria

1. **AC-1** A change by a user without the right for it changes nothing in the library,
   the game or the lists until it is approved. _Check: system test._
2. **AC-2** A user with Suggest can edit the lists of their own player, and cannot edit
   those of another. _Check: system test._
3. **AC-3** The same call with the same role gives the same result for a person and for
   an API key. _Check: system test._
4. **AC-4** A key cannot do more than its user, also after the user's role is lowered.
   _Check: system test._
5. **AC-5** A song rejected for one player can be suggested for another, and not again
   for the first. _Check: system test._
6. **AC-6** The history shows the user and the key of every approval and rejection.
   _Check: system test._

## Boundaries

### Covered by other PRDs

- Search and download → the [discovery](discovery.md) PRD.
- Edit playlists and favorites → the [players](players.md) PRD.

### Not planned

- An agent inside grooverr. Agents are outside and use the API.
- Votes and comments.
