---
status: accepted
date: 2026-12-28
---

# ADR-0012: Users, roles and keys

## Context

- Several people share one server. Each has their own taste, lists and level.
- Agents act for a person, or for everybody.
- Seerr gives every user rights, and a request waits only if the user lacks the
  right to approve it ([research](../research/seerr.md)). It has one API key for the
  whole server.

## Decision

**Rights belong to a user. People and agents follow the same rules.**

### Roles

| Role                 | Can do                                                                                                                         |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| **Member** (default) | Read and preview all, edit the lists of their own player and the lists for everybody                                           |
| **Editor**           | Also download, correct packs and songs, restore them, edit the lists and names of all players, edit courses                    |
| **Admin**            | Also manage users and sites, add and remove games and song folders, make players, delete packs and songs, and see all activity |

- A user without the right gets an error that names the role it needs. Nothing waits for
  approval.
- **An agent suggests** by editing a playlist
  ([ADR-0019](0019-domain-model.md#suggestions-are-playlists)). For one player it uses an API key of
  that player's user. With only Member it cannot download, so it can tell the person what to
  get.
- **Each agent or program has its own API key,** with a name such as `Laptop agent`. An agent for one person uses a key
  of that person's user, so the activity says who, and with what.
- A user can be linked to one player, the DeadSync profile
  ([ADR-0005](0005-player-data.md)). A user without a player is fine, such as an
  agent. So is a player without a user, such as a guest.

### Who can call a method

- **Each method says in the schema who can call it,** with the option `access` of `access.proto`:

  | Option                                    | Means                                                        |
  | ----------------------------------------- | ------------------------------------------------------------ |
  | `role = ADMIN`                            | This role or higher, whatever the call is about              |
  | `by_owner = {own: MEMBER, others: ADMIN}` | One role for your own, and a higher one for what others have |
  | `public = true`                           | No login. Only for CreateSession                             |

- **Your own is** all in your `users/{id}`, all in the `players/{id}` that your user is linked to, and what has your
  player in its field with the option `owner`. If that field is not set, it is for everybody and counts as your own. Today
  only `Playlist.player` is such a field.
- **One step before all methods checks it,** so no method has a check of its own. First it checks the login and the lowest
  role, before it reads the request. Then it looks at whose it is: from the paths in the request, or for a
  playlist from the database. A batch is refused if one of its paths is not allowed.
- **A method without the option is refused,** and `buf lint` fails for it. The comment does not repeat it, and `buf lint`
  checks that too.
- **The rest is a rule of the method,** and is in its comment: such as that the last Admin must keep the role.
- **What a user can do is a resource of its own,** `users/{id}/access`, with `role` and `player`. Only an Admin changes it.
  So a user can change all that can be written in `User`, and no field needs a role of its own. `User` shows both, but only
  to read.

### Login and keys

- A person logs in with a name and a password. The name is the ID of the user, such as `alice`, and never
  changes. Another name can be shown.
- **The first user** is made with CreateUser, with no login. That works only while there is no user, and
  this user is Admin. So the first person who opens the page owns the server, as in Jellyfin and the arr
  apps. An agent can make this user too, with a password from a store of secrets.
- A user without a password works only with keys, such as an agent. The last Admin always has a password.
- **A key cannot change a password,** and cannot make or delete a key with a higher role. Else a key with a
  low role could take over its user.
- **A user sees and ends only their own logins and keys,** and an Admin those of all.
- A new password ends all other logins of the user. So it is also the answer to a lost phone.
- **Who forgot the password gets a new one from another Admin.** If there is none, `grooverr reset-password <user>` on the server prints a new random one.
  - Who can run it can read the database already, so it needs no other check.
  - An agent can use it as well as a person: it asks nothing, only the password is in its output, and an error says what to do.
  - It works while the server runs. The server reads the login again for each call, and SQLite lets one program write at a time.
  - It never makes or upgrades a database. With another version, it changes nothing.
  - It does the same as a new password in the page: all logins of the user end, and the API keys stay. It is not in the list of activity, because no user
    did it.
  - The password is in the terminal, or in what an agent writes down. So the command says to set another one in the page.
- **An API key belongs to a user** and has a name. Its role is the same as that of its
  user or lower. A new key gets Member.
- A download keeps the name of the user who asked for it.
- **The log of the server has one line for each call,** also for those that read or fail: which method, which login, from
  which address, the result and the time. `/ping` and media are there only with `GROOVERR_LOG=debug`.
  - A wrong password is a warning. It names the user only if there is one: else it can be a password in the wrong field.
  - The address is that of the connection. With a proxy, that is the proxy, so the line also has the header
    `X-Forwarded-For` as it came. Anybody can send that header, so Grooverr decides nothing with it.
- **What users do is in one list,** the resource `Activity`, with one for each call: who, with which API key, when, which
  method, and all that it changed. The page shows it as recent activity, of all, of one user, or on one resource.
  - **A user sees an activity if they can read what it changed,** and an Admin sees all. So the activity on packs and
    playlists is for everybody, and that on API keys and logins only for the user themselves.
  - It has each call that writes and has worked, also if nothing is different after it.
  - It has all that the call changed before it answered: also the songs of a pack that was deleted. What follows in the
    background is not in it, such as songs that a refresh finds.
  - It names the fields that are different, but not their values. So no password or cookie is in it, and it cannot take
    a change back.
  - What the game or a person does in the files is not in it.
  - A test calls each method that writes, and checks that its activity is in the list.
- Passwords and keys are stored only as hashes. A key is shown once.

### A key for an agent on the server

- **`grooverr create-api-key <user> <name>` prints a new key,** and works while the server runs, as `reset-password` does. Who can run it can read the database
  anyway, so it gives nobody more than they had.
- **Only the key is in its output,** so an agent sends it into a file, and it is in no conversation or log.
- **The key has the role of its user,** so that of an Admin is an Admin. People let agents manage a whole server, from the container to the users, and an agent
  that stops halfway helps nobody. A lower role would protect nothing: who can run the command can read the database. For a lower one, a person makes the key in Settings.
- **What cannot be taken back is asked first.** The guides say so, `force` is needed to delete much, and the activity names the key.
- It is not an Activity, because no user did it. The key shows in the list of keys.

### The cookie of a session

- **CreateSession sets a cookie with a random secret,** and the browser sends it with each call, also for music and
  images. A tag such as `<audio>` cannot send the header of an API key. The database has only the hash.
- The step before all methods finds the user, from the cookie or the API key.
- **The settings:** `HttpOnly`, so that no script can read it, `SameSite=Lax`, `Path=/`, and `Secure` if the page is on
  HTTPS. On plain HTTP, as in most home networks, a browser would drop a `Secure` cookie.
- **A call with a cookie that is not a `GET` must come from our own page:** its `Origin` must be the address of the
  server. `SameSite` alone is not enough, because for a browser all ports of a host are one site. So another app on the
  same host could send an upload.
- **The other apps on that host get the cookie too,** because cookies do not know ports. If they are not trusted, give
  Grooverr a host name of its own.

## Alternatives considered

### Rules in CEL

- An expression for each method, such as `caller.role >= EDITOR || request.parent == caller.player`. It can say all. But we
  have only three kinds of rules, so 21 methods would repeat the same expression, and nobody could check with a simple rule
  that it is right. It would also need functions that read the database.

### A role on each field

- `User.role` would say that it needs Admin. Then the rights of a call depend on what is in its mask, and a reader must look
  at the fields to know who can call the method.

### A token that the page keeps itself

- As a JWT in the storage of the browser. Then any script on the page can read it, music and images need another way to
  log in, and a JWT cannot be ended before its time without a list on the server, which is a session again.

### Who made and changed it, as fields on each resource

- One call less to show it. But it is the same fact in two places, says only the last change, and is gone with the
  resource. Packs and playlists would have to know about users
  ([ADR-0022](0022-api-schema.md#order)).

### One entry for each change, with the user in it

- A shorter filter for one resource. But a call can change many resources, and each entry would have the same user, key,
  time and method. A call that changes nothing, such as a refresh, would have no place.

### An audit log only for Admins

- The usual name for who changed what, such as the audit events of GitLab. But users also want to see what the others
  did with a shared playlist. Jellyfin, Nextcloud and Home Assistant call that activity. For an Admin, the same list is
  the audit log.

### Downloads and scores as activity

- One list for all that happens. But the same fact would be in two places. The page can put the lists together.

### A user for each agent

- Then the user alone says who did something. But an agent that works for a person needs that person's player and
  rights, so there would be two users to keep the same. An API key has a name and its own role already.

### One shared login

- Simple, but the server cannot know whose lists to change.

### Separate rights for agents

- Two sets of rules for the same actions. A trusted agent can need more rights than a guest.

### Suggestions that wait for approval

- See [ADR-0019](0019-domain-model.md#suggestions-with-approval-as-in-seerr).

### One permission for each action, as in Seerr

- More exact, but hard to understand and test. Three roles cover a home.

### A PIN in a file on the server, as in Jellyfin

- [Jellyfin](../research/jellyfin.md#a-forgotten-password) asks for the name at the login, writes a PIN into a file, and takes the PIN in the page. The proof is the same:
  who can read the files of the server.
- But it needs two calls without a login, an end time, a limit for guesses, and a rule for who is in the local network. Behind a proxy, Grooverr does not
  know that.

### A password that the command asks for

- A person chooses it at once. But an agent would have to make one up and type it into a prompt, or put it into the history of a shell.

### Single sign-on

- Useful later. It would replace the password, not the roles.

### A key in the prompt that a person copies

- One step less, also for an agent on another computer. But a prompt stays in the history of the agent and with the provider of its model, and the page would make a key for
  each person who only looks.

### The agent makes the first user

- It works without the page. But then the agent chooses or hears the password of the Admin.

## Consequences

- Each person needs an account before they can use the web page.
- An Editor, person or agent, can fill the disk or the game with songs. Give this role only to
  those you trust.
- Users and keys are only in the database, so it needs a backup
  ([ADR-0018](0018-deployment.md)).
  If it is lost, songs and player data are not affected.
