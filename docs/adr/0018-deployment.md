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

| Folder    | Holds                                                                                                                                    |
| --------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `/data`   | `packs/` ([ADR-0004](0004-original-files.md)), `courses/`, `playlists/` for everybody, and `profiles/` ([ADR-0005](0005-player-data.md)) |
| `/config` | The database ([ADR-0021](0021-database-model.md)), its copies, and the preview cache                                                     |

- These are the paths in the container. In this and all other documents, `/data` and `/config` stand for the two folders,
  wherever they are.
- **The defaults are what the system has for this,** and a setting comes before them:

  | How it runs            | `/config`                 | `/data`                   | From                                                                      |
  | ---------------------- | ------------------------- | ------------------------- | ------------------------------------------------------------------------- |
  | Container              | `/config`                 | `/data`                   | The image sets the two variables                                          |
  | Service of systemd     | `/var/lib/grooverr`       | `/var/lib/grooverr/data`  | `STATE_DIRECTORY`, which systemd sets for `StateDirectory=`               |
  | Program that you start | `~/.local/state/grooverr` | `~/.local/share/grooverr` | The XDG folders of the user: `XDG_STATE_HOME` and `XDG_DATA_HOME`, if set |

- **All packs are in one folder,** as the courses, playlists and profiles are. How it is, is the resource `library`
  ([ADR-0022](0022-api-schema.md#the-library)).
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
- One variable is not needed to start: `GROOVERR_SITE_CACHE_HOURS`, how long the answer of a site is good ([ADR-0009](0009-sites.md#saved-answers)).
  It is a whole number from 1 to 720, and 24 by default. It belongs to no resource, and a resource for one number is too much.
- Another is `GROOVERR_CATALOGUE`. With `off`, no lists of packs are read from the sites in the background, and there is no catalogue ([ADR-0037](0037-one-catalogue.md#reading-the-sites)). The tests
  of the page use it, so that they ask no real site. The players that somebody chose are still read ([ADR-0046](0046-players-of-sites.md#reading)).
- A third is `GROOVERR_GAME_COURSES_DIRS`: the folder of the courses as each game sees it, as full paths with `;` between them
  ([ADR-0005](0005-player-data.md#the-score-of-a-course)). It is a variable because it is a folder, as the others.
- The folders: `GROOVERR_DATA_DIR` and `GROOVERR_CONFIG_DIR`. `GROOVERR_PACKS_DIR`,
  `GROOVERR_COURSES_DIR`, `GROOVERR_PLAYLISTS_DIR` and `GROOVERR_PROFILES_DIR` move one of them out of `/data`. Others are `GROOVERR_UMASK` and
  `GROOVERR_LOG`.
- **The default port is 9481.** `GROOVERR_PORT` changes it. The number comes from the name:
  1024 + SHA-256(`grooverr`) mod 31744. This range is below the ports that Linux gives to
  outgoing connections. IANA lists 9481 as unassigned, and no app of the arr stack uses it.

### Start and stop

- At start, `/config` must be writable. For all other folders, Grooverr needs only to read. It tests
  if it can write to the packs: the `Library` says so. For the others, the first
  write that fails gives an error with the folder. What does not work turns off only the features that need it.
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
