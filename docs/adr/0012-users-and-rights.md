# ADR-0012: Users, roles and keys

## Status

Proposed

## Date

2026-12-28

## Context

- Several people share one server. Each has their own taste, lists and level.
- Agents act for a person, or for everybody.
- Seerr gives every user rights, and a request waits only if the user lacks the
  right to approve it ([research](../research/seerr.md)). It has one API key for the
  whole server.

## Decision

**Rights belong to a user. People and agents follow the same rules.**

### Roles

| Role                  | Can do                                                                                                                    |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| **Suggest** (default) | Read and preview all, edit the lists of their own player, suggest everything else                                         |
| **Edit**              | Also download, choose what the game shows, choose the sync of a song, edit the lists of every player, approve suggestions |
| **Admin**             | Also manage users, sources and settings, and delete originals                                                             |

- To put a library song in a list that the user can edit also adds it to the game,
  whatever the role. It costs no download, and the song can be removed again.
- A key can edit the lists of its user's player. An agent that must only suggest gets its
  own user, without a player.
- A user can be linked to one player, the DeadSync profile
  ([ADR-0005](0005-player-data.md)). A user without a player is fine, such as an
  agent. So is a player without a user, such as a guest.

### Suggestions

- **The call is the same for everybody.** If the user has the right, it is done at
  once. If not, it becomes a suggestion that waits.
- A suggestion for a player's lists is approved by that player's user, or by Edit. All
  others are approved by Edit.
- The state of a suggestion (waiting, approved, rejected) is separate from the state
  of the work, such as a download.
- A rejection is remembered for one player, or for the library if the suggestion was
  for no player.

### Login and keys

- A person logs in with a name and a password. The first user is made at the first
  start, and is Admin.
- **An API key belongs to a user** and has a name. Its role is the same as that of its
  user or lower. A new key gets Suggest.
- History records the user and the key of each change.
- Passwords and keys are stored only as hashes. A key is shown once.

## Alternatives considered

### One shared login

- Simple, but the server cannot know whose lists to change or who approved.

### Separate rights for agents

- Two sets of rules for the same actions. A person with few rights needs
  suggestions as much as an agent does.

### One permission for each action, as in Seerr

- More exact, but hard to understand and test. Three roles cover a home.

### Single sign-on

- Useful later. It would replace the password, not the roles.

## Consequences

- Each person needs an account before they can use the web page.
- Users, keys, rejections and history are only in the database, so it needs a backup
  ([ADR-0018](0018-deployment.md)).
  If it is lost, songs and player data are not affected.
