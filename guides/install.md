# Install Grooverr

From a folder with songs to a server that starts by itself, with the settings, backups and upgrades.

To only try it, use the one command in the [README](https://github.com/odsod/grooverr#try-it). This guide is for a server that you keep.

## 1. Choose the folders

Grooverr uses the data folder of the game, such as `~/.local/share/deadsync` for DeadSync, as it is. You say in the browser what to use of it.

- **Give it the whole data folder,** and not only the songs. In it are also the players with their hearts, lists and scores.
- **Songs in another place, or a second game,** get a line of their own in step 2, such as `/mnt/songs:/data/songs`.
- **If a part of the game is in another place,** mount it where the game would have it, such as `/mnt/save:/data/deadsync/save`. Also do so for a link that leads out of the folder, because a container cannot follow it.
- The user that runs Grooverr must be able to read and write the folders. **With `:ro` after a folder,** it can only read it: you can look at everything and change nothing there.
- `/config` is for Grooverr alone. It holds the database, so it must be on a local disk, and not on a network disk.
- If the game is on another computer, sync its data folder with a tool such as Syncthing.

## 2. Start it with Docker

Save this as `compose.yaml`. Change the path on the left and the user, then run `docker compose up --detach`.

```yaml
services:
  grooverr:
    image: ghcr.io/odsod/grooverr
    # The owner of that folder. `id` shows yours.
    user: "1000:1000"
    ports:
      - "9481:9481"
    volumes:
      - config:/config
      - /path/to/deadsync:/data/deadsync
      # Only if songs are in another place.
      #- /path/to/songs:/data/songs
    # Only for a host with SELinux, such as Fedora.
    #security_opt: ["label=disable"]
    # It finishes the file that it writes.
    stop_grace_period: 1m
    restart: unless-stopped

volumes:
  config:
```

Each user can write in the volume `config`, so only the folder of the game decides which one to choose. If you use a folder of the computer in its place, such as `/srv/grooverr:/config`, it must belong to that user.

## Or start it with systemd

Get the program for Linux from the [releases](https://github.com/odsod/grooverr/releases). It needs glibc 2.38 or newer. Put it in `/usr/local/bin/`, make a user `grooverr`, and save this as `/etc/systemd/system/grooverr.service`. Then run `systemctl enable --now grooverr`.

```ini
[Unit]
Description=Grooverr
Wants=network-online.target
After=network-online.target

[Service]
User=grooverr
Group=grooverr
# Makes `/var/lib/grooverr` for the database. The games and songs are in `data` in it.
StateDirectory=grooverr
# Makes `/var/cache/grooverr` for what can be made again.
CacheDirectory=grooverr
# To have the games and songs in another place, change these two lines.
#Environment=GROOVERR_DATA_DIR=/srv/grooverr
#ReadWritePaths=/srv/grooverr
ExecStart=/usr/local/bin/grooverr
Restart=on-failure
# It finishes the file that it writes.
TimeoutStopSec=1min
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true

[Install]
WantedBy=multi-user.target
```

## 3. Make the first user

Open port 9481 of the server in a browser, and choose a name and a password. The first user is the Admin, so do this before others can open the page.

Then Grooverr shows the games and song folders that it found, and what is in the way. Say which to use, and who you are. To change it later, open Settings, "Games and songs".

An agent can do this for you: see the guide "Set up Grooverr" (`/docs/guides/set-up`).

## 4. Get the first songs

If you have no songs yet, look in Discover, or let a coding agent help you. The empty library shows a prompt that you can copy to it, such as:

```text
Help me start my simfile library with Grooverr at http://localhost:9481. Read http://localhost:9481/docs/guides/start-a-library first.
My user is alice. Ask me what I like to play, at which levels, and how much space I have. Then show me some packs with their sizes, and
get only those that I agree to.
```

The agent makes a key for itself if it is on the same computer and can run the program of the server. Else make one in Settings, under "Account".

## Link your player on ArrowCloud

This is only if the game sends your scores to ArrowCloud. Your plays from there then show among your own, also those from before you had Grooverr.

1. Open Settings, then Account, and search for your name under "You on other sites".
2. Several people can have one name. Look at the number of plays and the page of each, and link yourself.

Grooverr reads all your plays in the background, the newest first, and looks for new ones each day. "Refresh" looks at once.

- **The game sends the scores, and Grooverr sends nothing.** Your key for ArrowCloud stays on the game machine. Do not copy it to the server.
- A play that is also in the files of the game shows once.
- The page needs a player for your user. An Admin sets it in Settings, People, and can link other players there.

## Settings

Everything has a default. With Docker, change the port and the folders in `compose.yaml`, and not with these variables.

| Variable              | Default                | Is                                                                                                        |
| --------------------- | ---------------------- | --------------------------------------------------------------------------------------------------------- |
| `GROOVERR_PORT`       | `9481`                 | The port of the page and the API                                                                          |
| `GROOVERR_CONFIG_DIR` | `/config` in the image | The folder of the database                                                                                |
| `GROOVERR_DATA_DIR`   | `/data` in the image   | The folder with the songs and the games                                                                   |
| `GROOVERR_UMASK`      | `002`                  | Who can use new files. With `002`, the group can write them too                                           |
| `GROOVERR_CATALOGUE`  | `on`                   | With `off`, a site is asked only when somebody looks for something, and Discover has no list of all packs |
| `GROOVERR_LOG`        | `info`                 | How much is in the log, such as `warn` or `debug`                                                         |

**To see which course a play was of,** tell Grooverr where the machine of the game has its `courses` folder: `game_courses_directories` of the game, with UpdateGame. It is the full path, such as `/home/alice/.local/share/deadsync/courses` or `C:\Games\DeadSync\courses`, one for each machine. The game keeps the score of a course under the path of its file, and that path is another one in Docker and on another machine. Without this, Grooverr shows the score, but not the course.

Without the image, a service of systemd has the database in `/var/lib/grooverr` and the rest in `data` in it. A program that you start yourself uses `~/.local/state/grooverr` and `~/.local/share/grooverr`.

## If you forgot the password

Another Admin can set a new one for you in Settings. If there is none, run this on the server, with your name in the place of `alice`. Grooverr can run.

- **Docker:** `docker compose exec grooverr grooverr reset-password alice`
- **systemd:** `sudo -u grooverr GROOVERR_CONFIG_DIR=/var/lib/grooverr grooverr reset-password alice`

It prints a new password and ends all logins of that user. API keys go on working. Log in with the new password, and then set your own in Settings. If the name is wrong, the command lists all users.

## Open it from the internet

Grooverr has no HTTPS. Put a proxy with HTTPS in front of it, with a host name of its own. It does not work below a path of another site.

## Back it up

Back up the data folder of the game, your songs and `/config`. A plain copy of a database in use can be broken, so stop Grooverr first, or take a snapshot of the disk.

## Upgrade it

- **Docker:** `docker compose pull && docker compose up --detach`. **systemd:** replace the program, and start the service again.
- Grooverr upgrades its database at the start, and keeps a copy of the old one in `/config`.
- **After the upgrade to the version with several games,** say once more which folders to use, link your player on ArrowCloud again, and mount the whole data folder of the game in place of `/data/packs` and the three others.
- **While Grooverr is new, an upgrade can lose users, keys and settings.** Read the notes of the release first. Songs, playlists, hearts and scores are files of the game, and stay.
- To go back, start the old version. It does not take the new database, and its log shows the command that puts the right copy back.
