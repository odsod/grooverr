---
status: accepted
date: 2026-12-28
---

# ADR-0018: Deployment

## Context

- Grooverr runs on a home server, often beside the arr apps and Jellyfin. Their users know
  Compose files, a `/config` folder and one mount for all media.
- Hosts already have tools for backup, HTTPS, updates and monitoring.

## Decision

**We own what only Grooverr can do correctly. The tools of the host do the rest.**

| Ours                                       | Not ours                                         |
| ------------------------------------------ | ------------------------------------------------ |
| Container image and program file           | Installing new versions                          |
| Example Compose file and systemd unit      | Kubernetes, app stores, system packages, Windows |
| Checks at start, and clear errors          | HTTPS and access from the internet               |
| Upgrade of the database, with a copy first | Scheduled backups                                |
| `/ping`, health issues and logs            | Monitoring and alerts                            |
| A guide for all of this                    | File sync, and the settings of the game machine  |

### Releases

- GitHub Actions builds everything, from the same commit, after `mise run build` passes.
- **Images** go to `ghcr.io`, for `amd64` and `arm64`. **Program files** for Linux go to
  the release page of the repo, with checksums.
- **A merge into `main` is a release,** with no step by hand. For the exception, see
  [ADR-0041](0041-checks-of-a-change.md#a-release-needs-a-change-in-grooverr). A merge that comes while an older one waits for its turn can share its
  release.
- **The version is the date:** year, month and a number that starts at 1 in each month, such as `2026.12.3`. The tag in the repo is
  `v2026.12.3`. It is a valid semantic version, so all tools can sort it.
- The image has the version as its tag, and `latest`. Both have both architectures, and Docker takes the right one. There is no
  `edge`, because it would be the same as `latest`.
- The version says nothing about what a change breaks. The notes of the release do. While the project is unstable, a release can
  leave out data that does not fit its database ([ADR-0026](0026-database-migrations.md)).
- The version is only in the tag and in the programs of a release. In the repo it stays `0.0.0`, so no release needs a commit.
- The program files need Linux with glibc 2.38 or newer. On an older one, use the image.

### Two ways to run it

- **Container: the default.** The guide and the example start here.
- **systemd: also supported.** It is the same program with the same settings.
- The program does not ask which one it is. It reads environment variables, writes logs to
  standard output, and stops on `SIGTERM`.

### Folders

| Folder    | Holds                                                                                                                                                 |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/data`   | All that Grooverr shares with games: their data folders and the song folders ([ADR-0056](0056-games-and-song-folders.md)). It sees nothing outside it |
| `/config` | The database ([ADR-0021](0021-database-model.md)), its copies, and the cache                                                                          |

- These are the paths in the container. In this and all other documents, `/data` and `/config` stand for the two folders,
  wherever they are.
- **The defaults are what the system has for this,** and a setting comes before them:

  | How it runs            | `/config`                  | `/data`                  | From                                                                                                |
  | ---------------------- | -------------------------- | ------------------------ | --------------------------------------------------------------------------------------------------- |
  | Container              | `/config`                  | `/data`                  | The image sets the two variables                                                                    |
  | Service of systemd     | `/var/lib/grooverr`        | `/var/lib/grooverr/data` | `STATE_DIRECTORY`, which systemd sets for `StateDirectory=`                                         |
  | Program that you start | `$XDG_STATE_HOME/grooverr` | `$XDG_DATA_HOME`         | The [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir-spec/latest/) |

- **What is where in `/data` is not a setting of the server.** A person or an agent says it after the start ([ADR-0056](0056-games-and-song-folders.md)).
- **In a container, `/data` and `/config` must be mounted.** If one is not, all in it is lost with the container, and a health issue says so.
  - Grooverr reads that from `/proc/self/mountinfo`: a folder that is on the disk of the container itself is lost. It is a container if the root is an `overlay`, or Docker or Podman left its mark.
  - For `/data` it is enough if a folder in it is mounted, such as `/data/deadsync`. Then a song folder or game beside it has the problem itself.
- **Without a container, Grooverr follows the XDG specification.** If a variable is not set, its default there counts: `~/.local/state` and `~/.local/share`. One that is not a full path is
  ignored.
  - `/data` is the whole `$XDG_DATA_HOME`, because games have their data folders there, such as `$XDG_DATA_HOME/deadsync`. So Grooverr finds a game with nothing to set.
  - Some games do not follow the specification: `~/.itgmania`, `~/.stepmania-5.1` and `~/.project-outfox`. These are in the list too, if they are there and `GROOVERR_DATA_DIR` is not set.
  - What Grooverr makes itself is in a folder of its own: a new song folder is `$XDG_DATA_HOME/grooverr/songs`.
  - What can be made again, such as the archives for previews, is in `$XDG_CACHE_HOME/grooverr`. In a container it is `/config/cache`, and for systemd `CacheDirectory=`.
  - There is no file in `$XDG_CONFIG_HOME`, because Grooverr has no file of settings.
  - For a game in another place, such as a portable one, set `GROOVERR_DATA_DIR` to a folder that is above all.
- **The database is never in `/data`,** so `/data` can be read-only as a whole ([ADR-0056](0056-games-and-song-folders.md#read-only)).
- **In the image, each user can write in `/config`** (mode 1777). A new volume gets that from the image, so the command of the README works with any `--user`. The
  database itself is private (0600). A folder of the computer keeps its own rights, and if it cannot be written, the server does not start and names both users.
- `/config` must be on a local disk. SQLite is not safe on a network disk
  ([research](../research/sqlite.md#network-disks)).

### User and permissions

- The program never runs as root: it refuses to start. The image has the user 1000, and `user:` in Compose or
  `User=` in systemd chooses another.
- Files in `/data` get their permissions from the umask, also when they replace a private
  file. `GROOVERR_UMASK` sets it. The default, 002, lets a shared group read and write, as
  the arr apps advise.
- Only the owner can read the database and its copies (0600), because they have the hashes of
  passwords. `/config` itself stays as the user made it.

### Settings

- Environment variables, such as `GROOVERR_PORT`, for what is needed to start: address,
  folders, umask and log level. All else has a resource of its own, such as a user or site. So
  there is no page of settings.
- The folders: `GROOVERR_DATA_DIR` and `GROOVERR_CONFIG_DIR`. Others are `GROOVERR_UMASK` and `GROOVERR_LOG`.
- `GROOVERR_CATALOGUE` is only for tests. With `off`, no lists of packs are read from the sites in the background, and there is no catalogue
  ([ADR-0037](0037-one-catalogue.md#reading-the-sites)), so that the tests of the page ask no real site. The guide does not name it.
- **The default port is 9481.** `GROOVERR_PORT` changes it. The number comes from the name:
  1024 + SHA-256(`grooverr`) mod 31744. This range is below the ports that Linux gives to
  outgoing connections. IANA lists 9481 as unassigned, and no app of the arr stack uses it.

### Start and stop

- At start, `/config` must be writable. For all other folders, Grooverr needs only to read. It tests
  if it can write to each song folder and game: `writable` says so. Read-only is supported, and not a fault ([ADR-0056](0056-games-and-song-folders.md#read-only)). What does not work turns off only the features that need it.
- On stop, it finishes or drops the file it writes. After a crash, it removes its half
  files at the next start. The queue goes on where it was.

### Upgrades

- The new version upgrades the database at start. It first makes a safe copy in `/config`,
  and keeps those of the last three versions.
- If the upgrade fails, the database is as before, and the program stops with an error
  ([ADR-0026](0026-database-migrations.md)).
- An older version refuses a newer database, and shows the command that puts the right copy back.

### Health and backup

- `/ping` needs no login and says if the server and its database work, and the version of Grooverr. The image uses it
  as its health check. Problems with advice are health issues ([ADR-0013](0013-api.md)).
- The guide says what to back up: `/data` and `/config`. For the database: a snapshot of
  the disk, a stop first, or SQLite's own backup command. A plain copy of a live database
  can be broken.

## Alternatives considered

### `PUID` and `PGID`

- [Known from the arr images](../research/linuxserver.md), but the container must start as
  root to change its user. `user:` does the same job without root.

### Scheduled backups, as in Sonarr

- A backup beside the original does not survive a lost disk, so a user needs another tool
  anyway. [Seerr](../research/seerr.md#deployment) has none either.

### A path below another site, such as `/grooverr`

- The arr apps have it. A host name of its own works with any proxy, and needs no code.
- [Sonarr](../research/sonarr.md#below-a-path-of-another-site) and [Jellyfin](../research/jellyfin.md#below-a-path-of-another-site) have a setting for it, which is empty by default.
  [Seerr](../research/seerr.md#below-a-path-of-another-site) has none, and people use it with a host name of its own.
- The code is not the largest part. Each link in the guides, each client and the skill in `/.well-known/` would have to know the path, and each test of the page would run twice. In Jellyfin, it breaks some
  clients.
- If it is needed after all, Sonarr has the best way: the server answers below the path, and writes it into the page when it sends it.

## Consequences

- Users of the arr images must use `user:` in place of `PUID`.
- We test two ways to run it. In CI, the image must start and answer `/ping`: on `main`, and in a pull request that
  changes how it is built.
- A user without any backup tool can lose users, keys and sites.
