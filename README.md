# Grooverr

> [!WARNING]
> Grooverr is unstable and in active development. There is no guarantee that it works, or that it won't eat your hamster.

**Find, organize and preview your dance game songs.**

Grooverr is a self-hosted server for your simfile library. Think Jellyfin and Sonarr, but for DeadSync and ITGmania. It is built from parts of
[DeadSync](https://github.com/pnn64/deadsync).

![The library, with a song that plays and its arrows](docs/screenshots/library.png)

## Try it

You need Docker and a folder with songs. Put the path of that folder in the third line:

```sh
docker run --detach --name grooverr --publish 9481:9481 \
  --volume grooverr:/config \
  --volume /path/to/Songs:/data/packs:ro \
  ghcr.io/odsod/grooverr
```

Open <http://localhost:9481> and choose a name and a password. Your songs show while Grooverr reads them.

`:ro` means that Grooverr can only read the folder, so it cannot change your songs. On Fedora and other systems with SELinux, add
`--security-opt label=disable`.

To remove it: `docker rm --force grooverr && docker volume rm grooverr`.

## What it does

- Search your packs by song, artist, step artist, level or BPM.
- Find the charts that you have never played.
- Hear a song and see its arrows in the browser.
- Make playlists and courses, and set hearts. They show in the game.
- See your scores, and what got better.
- Find packs on StepManiaOnline and Zenius-I-vanisher, and download them.
- Do the same from a script or an agent. The API is documented on your own server, at `/docs`.

![Discover, with the songs of a pack and the levels of one song](docs/screenshots/discover.png)

<p align="center">
  <img src="docs/screenshots/scores.png" width="67%" alt="Scores: the plays of each day, and how many were passed at each level">
  <img src="docs/screenshots/phone.png" width="31.9%" alt="The library on a phone">
</p>

Hearts, playlists and scores need DeadSync. With ITGmania you can search, listen and download.

## Keep it

To make playlists and download packs, Grooverr must write to the folders of the game. Change the paths in
[`deploy/compose.yaml`](deploy/compose.yaml), and start it with `docker compose up --detach`.

If the game is on another computer, sync the folders with a tool such as Syncthing.

Grooverr changes a pack only when you ask it to correct one, and it keeps the original. It has no HTTPS, so put a proxy in front of it if it is on
the internet.

Without Docker, use the Linux program from the [releases](https://github.com/odsod/grooverr/releases) and the
[systemd service](deploy/grooverr.service). Settings, backups and upgrades are in [ADR-0018](docs/adr/0018-deployment.md).

## Thanks to DeadSync

Grooverr is built from parts of [DeadSync](https://www.deadsync.dance), a free dance game engine by [pnn64](https://github.com/pnn64).

If you like Grooverr, [buy the author of DeadSync a coffee](https://www.buymeacoffee.com/PerfectTaste).

## State

An upgrade can lose users, keys and settings when the database changes. Songs, playlists, hearts and scores are files of the game,
and stay.

Report bugs and ideas as an [issue](https://github.com/odsod/grooverr/issues). There is no promise that it is read or fixed.
The [board](https://github.com/odsod/grooverr/issues/views/MDQ6VmlldzQ2NzQz) shows what is next.

To work on the code, start with [`AGENTS.md`](AGENTS.md). The license is [GPL-3.0](LICENSE).
