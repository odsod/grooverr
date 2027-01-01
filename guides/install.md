# Install Grooverr

From a folder with songs to a server that starts by itself, with the settings, backups and upgrades.

To only try it, use the one command in the [README](https://github.com/odsod/grooverr#try-it). This guide is for a server that you keep.

## 1. Choose the folders

Grooverr uses the folders that the game uses. In the folder of DeadSync, they are:

| Folder of DeadSync | In Grooverr       | Holds                                 |
| ------------------ | ----------------- | ------------------------------------- |
| `songs`            | `/data/packs`     | The packs, each with its songs        |
| `courses`          | `/data/courses`   | The courses                           |
| `playlists`        | `/data/playlists` | The playlists for everybody           |
| `save/profiles`    | `/data/profiles`  | The players: hearts, lists and scores |

- They must exist before the start, and the user that runs Grooverr must be able to read and write them. If it can only read them, you can look at everything and change nothing.
- `/config` is for Grooverr alone. It holds the database, so it must be on a local disk, and not on a network disk.
- If the game is on another computer, sync the four folders with a tool such as Syncthing.

## 2. Start it with Docker

Save this as `compose.yaml`. Change the four paths on the left and the user, then run `docker compose up --detach`.

```yaml
services:
  grooverr:
    image: ghcr.io/odsod/grooverr
    # The owner of the four folders. `id` shows yours.
    user: "1000:1000"
    ports:
      - "9481:9481"
    volumes:
      - config:/config
      - /path/to/deadsync/songs:/data/packs
      - /path/to/deadsync/courses:/data/courses
      - /path/to/deadsync/playlists:/data/playlists
      - /path/to/deadsync/save/profiles:/data/profiles
    # The folder of the courses as the game sees it, to show which course a play was of.
    #environment: ["GROOVERR_GAME_COURSES_DIRS=/path/to/deadsync/courses"]
    # Only for a host with SELinux, such as Fedora.
    #security_opt: ["label=disable"]
    # It finishes the file that it writes.
    stop_grace_period: 1m
    restart: unless-stopped

volumes:
  config:
```

The volume `config` belongs to user 1000. For another user, use a folder of that user in its place, such as `/srv/grooverr:/config`.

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
# Makes `/var/lib/grooverr` for the database. All else is in `data` in it, such as `packs`.
StateDirectory=grooverr
# To have the packs and all else in another place, change these two lines.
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

Then look at Settings. It says if a folder cannot be read or written.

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

| Variable                     | Default                        | Is                                                                                                        |
| ---------------------------- | ------------------------------ | --------------------------------------------------------------------------------------------------------- |
| `GROOVERR_PORT`              | `9481`                         | The port of the page and the API                                                                          |
| `GROOVERR_CONFIG_DIR`        | `/config` in the image         | The folder of the database                                                                                |
| `GROOVERR_DATA_DIR`          | `/data` in the image           | The folder that has the next four                                                                         |
| `GROOVERR_PACKS_DIR`         | `packs` in the data folder     | The packs                                                                                                 |
| `GROOVERR_COURSES_DIR`       | `courses` in the data folder   | The courses                                                                                               |
| `GROOVERR_GAME_COURSES_DIRS` |                                | The same folder as the games see it, so that a play of a course says which one                            |
| `GROOVERR_PLAYLISTS_DIR`     | `playlists` in the data folder | The playlists for everybody                                                                               |
| `GROOVERR_PROFILES_DIR`      | `profiles` in the data folder  | The players                                                                                               |
| `GROOVERR_UMASK`             | `002`                          | Who can use new files. With `002`, the group can write them too                                           |
| `GROOVERR_SITE_CACHE_HOURS`  | `24`                           | How long the answer of a site is good, from 1 to 720 hours                                                |
| `GROOVERR_CATALOGUE`         | `on`                           | With `off`, a site is asked only when somebody looks for something, and Discover has no list of all packs |
| `GROOVERR_LOG`               | `info`                         | How much is in the log, such as `warn` or `debug`                                                         |

**To see which course a play was of,** set `GROOVERR_GAME_COURSES_DIRS` to the full path of the `courses` folder as the game sees it, such as `/home/alice/.local/share/deadsync/courses` or `C:\Games\DeadSync\courses`. Put `;` between the paths of several machines. The game keeps the score of a course under the path of its file, and that path is another one in Docker and on another machine. Without this, Grooverr shows the score, but not the course.

Without the image, a service of systemd has the database in `/var/lib/grooverr` and the rest in `data` in it. A program that you start yourself uses `~/.local/state/grooverr` and `~/.local/share/grooverr`.

## If you forgot the password

Another Admin can set a new one for you in Settings. If there is none, run this on the server, with your name in the place of `alice`. Grooverr can run.

- **Docker:** `docker compose exec grooverr grooverr reset-password alice`
- **systemd:** `sudo -u grooverr GROOVERR_CONFIG_DIR=/var/lib/grooverr grooverr reset-password alice`

It prints a new password and ends all logins of that user. API keys go on working. Log in with the new password, and then set your own in Settings. If the name is wrong, the command lists all users.

## Open it from the internet

Grooverr has no HTTPS. Put a proxy with HTTPS in front of it, with a host name of its own. It does not work below a path of another site.

## Back it up

Back up the four folders and `/config`. A plain copy of a database in use can be broken, so stop Grooverr first, or take a snapshot of the disk.

## Upgrade it

- **Docker:** `docker compose pull && docker compose up --detach`. **systemd:** replace the program, and start the service again.
- Grooverr upgrades its database at the start, and keeps a copy of the old one in `/config`.
- **While Grooverr is new, an upgrade can lose users, keys and settings.** Read the notes of the release first. Songs, playlists, hearts and scores are files of the game, and stay.
- To go back, start the old version. It does not take the new database, and its log shows the command that puts the right copy back.
