# Grooverr

> [!WARNING]
> This project is unstable and for my personal use only. If you try Grooverr, there are no guarantees that it will work, and that it won't eat your hamster.

A self-hosted server that finds, curates and serves dance game simfiles. It
does for DeadSync and ITGmania what the arr apps and Jellyfin do for video, in
one app: people use its web page, and agents use its API.

## Run it

The web page has the library, the hearts, playlists, courses and scores, a preview of a song with its arrows, and a search for new packs. The rest is not built yet. This builds the server from the source.

1. Put your packs in one folder with the name `packs`, such as `/srv/dance/packs`. The game can read the same folder. Grooverr changes a pack
   only when you ask for it, and keeps the original ([ADR-0004](docs/adr/0004-original-files.md)).
2. In [`deploy/compose.yaml`](deploy/compose.yaml), set the folder above it, such as `/srv/dance`, and the user that owns it.
3. Make the folder for the database, and start the server:

   ```sh
   mkdir deploy/config
   docker compose --file deploy/compose.yaml up --detach
   ```

4. Make the first user, who is an Admin. Do it at once: until then, anyone who reaches the server can.

   ```sh
   curl http://localhost:9481/grooverr.v1.UserService/CreateUser \
     --header 'Content-Type: application/json' \
     --data '{"id": "ann", "user": {"password": "a long password"}}'
   ```

- **Without a container:** `tools/fetch-deadsync.sh`, `cargo build --release`, and the example
  [`deploy/grooverr.service`](deploy/grooverr.service) for systemd. The build needs `git`, a C compiler, and the libraries
  `libdbus-1` and `libxcb` with its development files.
- **Settings** are environment variables: [ADR-0018](docs/adr/0018-deployment.md#settings). So are the two folders. Without a
  container, their [defaults](docs/adr/0018-deployment.md#folders) are those of the system.
- **Is it well?** `http://localhost:9481/ping` says if the server and its database work.
- **Internet:** Grooverr has no HTTPS. Put a proxy such as Caddy in front of it.
- **Go back to an older version:** start it. It refuses the newer database, and shows the command that puts the copy from
  before the upgrade back.
- **Back up** `/data` and `/config`. Stop the server first, because a copy of a database in use can be broken.

## Agents

An agent uses the API with a key of a user. First log in, then make a key with `CreateApiKey`:

```sh
curl --cookie-jar cookie http://localhost:9481/grooverr.v1.SessionService/CreateSession \
  --header 'Content-Type: application/json' \
  --data '{"parent": "users/ann", "session": {"password": "a long password"}}'
curl --cookie cookie http://localhost:9481/grooverr.v1.ApiKeyService/CreateApiKey \
  --header 'Origin: http://localhost:9481' \
  --header 'Content-Type: application/json' \
  --data '{"parent": "users/ann", "api_key": {"display_name": "Agent"}}'
```

The answer has `secretValue`. Set the two variables, install the skill, and read `/docs` for the guides and the API:

```sh
export GROOVERR_URL=http://localhost:9481
export GROOVERR_API_KEY=<secretValue>
npx skills add "$GROOVERR_URL"
curl -sS "$GROOVERR_URL/docs"
```

## Issues

Bugs, problems with the API and missing features go into the [issues](https://github.com/odsod/grooverr/issues), from people and agents
alike. All are welcome, but there is no guarantee if or when one is read or fixed. Issues are public, so leave out keys, addresses and names.

## Docs

- What a player sees and does: [`docs/prd/`](docs/prd/).
- How it is built: [`docs/adr/`](docs/adr/). Start with
  [ADR-0002](docs/adr/0002-high-level-architecture.md).
- The things in it and how they relate: [`docs/domain-model.md`](docs/domain-model.md).
- The evidence behind the design: [`docs/research/`](docs/research/).
- What is open and what is next: the [board](https://github.com/odsod/grooverr/issues/views/MDQ6VmlldzQ2NzQz). Larger work has a plan in [`docs/plans/`](docs/plans/).
