---
status: draft
updated: 2027-01-01
design:
  - ../adr/0012-users-and-rights.md
  - ../adr/0031-documentation-for-agents.md
---

# PRD: First library

## Problem

- An empty library is the hardest moment. A new player does not know the names of packs, events or step artists, so they do not know what to
  search for.
- They can say what they like, how hard they play and how much space they have. An agent can turn that into packs.

This PRD is about a person without songs. Who has songs already starts with the [existing library](existing-library.md) PRD.

## Behavior

- Start Grooverr with an empty folder → make the first user → confirm the new song folder that the page proposes → the library says that it has no packs, and shows a prompt for a coding agent,
  with a button to copy it.
- Paste the prompt to any agent that can read web pages and run commands → it reads the guide of the server, and gets a key for itself. The person
  types no key and no password into the conversation.
- The agent asks what the person likes, at which levels, and how much space they have → it proposes a few packs, with a reason and the size of each.
- Say yes to some of them → the agent gets those and no others, and names songs to start with.
- Say no → nothing is downloaded, and the agent can propose others.
- With the first pack in the library, the prompt is gone.
- A Member cannot download, so they do not see the prompt.

### When something fails

- The agent is on another computer than the server → it asks the person to make a key in Settings.
- Grooverr cannot write in the folder → the agent says so before it proposes anything, and what to change.
- The sites are not read yet → Grooverr says which, and the agent waits, because until then levels, tags and dates are missing or wrong. A site is down → the agent says so, and goes on without it.
- The agent may not download, such as by the rules of its maker → it says so, and gives the person a link to each pack on the page, to get it with one press.
- A download fails → the agent says which, and the others go on.
- The folder is gone, is probably the [wrong one](existing-library.md#step-1-look), or Grooverr still reads it → no prompt shows, because the library is perhaps not empty.

## Acceptance criteria

1. **AC-1** An empty library shows an Editor the prompt, with the address of the server and the name of the user, and without a secret. A Member, and a
   library with songs, have no prompt. _Check: page flow._
2. **AC-2** On the server, one command makes a key while Grooverr runs. Only the key is in its output, and the key has the role of
   its user. _Check: system test._
3. **AC-3** With only the prompt and a person who answers its questions, an agent gets from an empty folder to songs that fit, asks before the first
   download, and stays under the space that the person gave. Agents of at least two kinds do it. _Check: manual, before a release that changes the guide._

## Boundaries

### Covered by other PRDs

- Find and download packs → the [discovery](discovery.md) PRD.
- Suggest songs of the library → the [players](players.md) PRD.

### Not planned

- An agent inside Grooverr, or an account with a provider of models.
- A limit in Grooverr for what an agent downloads. The guide tells it to ask, and an Editor can download without asking.
- Downloads that go on by themselves later.
