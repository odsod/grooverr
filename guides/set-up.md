# Set up Grooverr

From a computer with a dance game, or only a folder with songs, to a server that shows the songs and the scores of its player.

This guide is for you, the agent. Ask before you start a container, and before you add anything. If a step is done already, go on with the next one.

## 1. Find the game and the songs

Look on the computer, and change nothing. These are the usual data folders:

| Game           | Linux                     | Windows                    | macOS                                         |
| -------------- | ------------------------- | -------------------------- | --------------------------------------------- |
| DeadSync       | `~/.local/share/deadsync` | `%APPDATA%\deadsync`       | `~/Library/Application Support/deadsync`      |
| ITGmania       | `~/.itgmania`             | `%APPDATA%\ITGmania`       | `~/Library/Application Support/ITGmania`      |
| StepMania 5.1  | `~/.stepmania-5.1`        | `%APPDATA%\StepMania 5.1`  | `~/Library/Application Support/StepMania 5.1` |
| Project OutFox | `~/.project-outfox`       | `%APPDATA%\Project OutFox` | `~/Library/Preferences/Project OutFox`        |

- A portable game has its data beside the program, and a file `portable.txt`, `portable.ini` or `Portable.ini`.
- The data folder of DeadSync has `save/profiles`, and that of the others `Save/LocalProfiles`. The songs are in `songs` or `Songs`, often in the same folder.
- Songs can also be somewhere else: `AdditionalSongFoldersReadOnly` in `deadsync.ini`, or `AdditionalSongFolders` in `Preferences.ini`.
- **Do not open `groovestats.ini` or `arrowcloud.ini` in a profile.** They hold the login keys of the person.
- If you find nothing, ask the person where the songs are. If they have none, an empty start is fine.

Tell the person what you found, and ask:

- Is this the right one, and is anything missing?
- **May Grooverr change files there?** With yes, hearts, playlists and downloads work. With no, mount it as read-only: they can look at all of it, and nothing can change.

## 2. Start it

With Docker or Podman. Show the person the command with the real paths, and wait for a yes.

```sh
docker run --detach --name grooverr --publish 9481:9481 \
  --restart unless-stopped \
  --user "$(id -u):$(id -g)" \
  --volume grooverr:/config \
  --volume "$HOME/.local/share/deadsync:/data/deadsync" \
  ghcr.io/odsod/grooverr
```

- **Mount each folder below `/data`,** such as `/data/deadsync`, `/data/itgmania` and `/data/songs`. Mount the whole data folder of a game, and not only its songs. Leave the line out if there is none. If a part of a game is in another place, or is a link to one, mount it where the game would have it, such as `/mnt/save:/data/deadsync/save`.
- For read-only, add `:ro` after `/data/deadsync`. Never add it to `/config`.
- `--user` is the owner of the folder. It must not be root. On Windows, leave it out.
- With Podman without root, add `--userns keep-id`.
- On a system with SELinux, such as Fedora, add `--security-opt label=disable`.
- If port 9481 is in use, change the first number.
- For a Compose file or systemd, see the guide "Install Grooverr" (`/docs/guides/install`).

It is ready when `curl http://localhost:9481/ping` answers, after some seconds. If it does not, read `docker logs grooverr`.

Other devices on the network can open the page too. If the person does not want that, use `--publish 127.0.0.1:9481:9481`.

## 3. Make the first user

Ask the person to open `http://localhost:9481`, and to choose a name and a password. Ask only for the name. They can stop at the next question of the page, because you do the rest.

**Never ask for the password.** If you have a store of secrets that the person uses, you can make the user yourself with `CreateUser`, which needs no key for the first one.

Then ask if you may make a key. It can do what its user can, and the first user is an Admin. They can delete it in Settings, under "Account".

Send it into a file, so that it does not show in your output. Here the name is `alice`:

```sh
umask 077 && mkdir -p ~/.config/grooverr
docker exec grooverr grooverr create-api-key alice "Laptop agent" > ~/.config/grooverr/api-key
export GROOVERR_URL=http://localhost:9481 GROOVERR_API_KEY="$(cat ~/.config/grooverr/api-key)"
```

If each of your commands has a new shell, put the last line before each call. Now read `$GROOVERR_URL/docs`, which says how to call the API. The pages below are also on the server.

## 4. Say what to use

Page: `/docs/DetectGames,DetectSongFolders,CreateGame,CreateSongFolder,GetSongFolder`

1. Call `DetectGames` and `DetectSongFolders`. They add nothing.
2. Correct what is in `problems` first:
   - `STORAGE_NOT_KEPT`: nothing is mounted there, and all is lost with the container. Go back to step 2.
   - `NOT_WRITABLE`: the folder is of another user. `message` has both numbers. Start the container again with the right `--user`.
3. If a folder is missing, `other_directories` says what the server sees. Correct the mount.
4. Show the person what was found, with the number of players and packs. Ask which to add.
5. Call `CreateGame` and `CreateSongFolder` with those, as they came. Add the songs of a game as a song folder too. If there are no songs at all, call `CreateSongFolder` with no `directory`, if the person wants a new, empty one.
6. Call `GetSongFolder` until its `state` is `ACTIVE`, and tell the person how many songs there are.

- `writable` is not true and there is no problem: it is read-only, as the person chose, or Grooverr only reads this game. There is nothing to correct.
- **For DeadSync, set `game_courses_directories`** to its `courses` folder on the computer, such as `/home/alice/.local/share/deadsync/courses`. Without it, Grooverr does not know which course a score is of.
- For another game, set `time_zone`, such as `Europe/Stockholm`. The server in a container does not know it.

## 5. Say who they are

Page: `/docs/ListGameProfiles,UpdateUserAccess,UpdateGameProfile`

1. Call `ListGameProfiles` with the parent `games/-`. Show the names with their number of plays, and ask which one the person is.
2. Call `UpdateUserAccess` for `users/alice/access`, with the `player` of that profile.
3. If the person is in two games and the two profiles have different players, offer to join them: `UpdateGameProfile` with the same `player`. Then the hearts, lists and scores are together.

If they are nobody of them, or there is no game, go on. Search and sound work without a player.

## 6. Say what is next

Tell the person the address of the page, what works, and what does not, such as downloads with a read-only folder. Offer one thing:

- No songs yet: the guide "Start a library" (`/docs/guides/start-a-library`).
- Songs: a playlist with songs that fit them, with the guide "Suggest songs" (`/docs/guides/suggest-songs`).
- Scores on ArrowCloud: link them, as the guide "Install Grooverr" (`/docs/guides/install`) says.
