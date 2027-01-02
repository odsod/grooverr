# Grooverr

> [!WARNING]
> Grooverr is unstable and in active development. There is no guarantee that it works, or that it won't eat your hamster.

**Find, organize and preview your dance game songs.**

Grooverr is a self-hosted server for your simfile library. Think Jellyfin and Sonarr, but for DeadSync and ITGmania. It is built from parts of
[DeadSync](https://github.com/pnn64/deadsync).

![The library, with a song that plays, its arrows, and the radar of its chart](docs/screenshots/library.png)

## Try it

You need Docker, and DeadSync, ITGmania or only a folder with songs. Put the path of the data folder of your game in the fourth line, such as `~/.local/share/deadsync`
or `~/.itgmania`:

```sh
docker run --detach --name grooverr --publish 9481:9481 \
  --user "$(id -u):$(id -g)" \
  --volume grooverr:/config \
  --volume /path/to/deadsync:/data/deadsync:ro \
  ghcr.io/odsod/grooverr
```

Open <http://localhost:9481> and choose a name and a password. Grooverr shows the games and the songs that it found. Say which to use, and who you are.

Songs in another place, or a second game, are one more line: `--volume /path/to/songs:/data/songs:ro`. Grooverr looks in all that is below `/data`.

`:ro` means that Grooverr can only read the folder, so it cannot change your files. Without it, hearts, playlists and downloads work too. On Fedora and other systems with SELinux, add
`--security-opt label=disable`.

Or give this to your coding agent. It finds the game, and asks before it starts or adds anything:

```text
Set up Grooverr on this computer for me. Read https://raw.githubusercontent.com/odsod/grooverr/main/guides/set-up.md first, and follow it.
```

To remove it: `docker rm --force grooverr && docker volume rm grooverr`.

## What it does

- Search your packs by song, artist, step artist, level or BPM.
- Find the charts that you have never played.
- See what a chart is about in the Grooverr Radar: speed, stream, holds, jumps, twist and tricks.
- Hear a song and see its arrows in the browser.
- Make playlists and courses, and set hearts. They show in the game.
- See your scores, and what got better. Your plays on ArrowCloud show too, if you link your player there.
- Follow players of ArrowCloud, and find the packs and songs that they play.
- See what the dance game sites know about the packs that you already have: event, step artists, tags and how much people play them. You do nothing for it,
  and your files stay as they are.
- Find packs in one catalogue of StepManiaOnline, Etterna Online, ITGdb, the reenigne mirror, Simfile Archive and ddrpad.com: by what people play now,
  your level, an event or a step artist. Then download them.
- Do the same from a script or an agent. The API is documented on your own server, at `/docs`.

![Discover, with the songs of a pack and the levels of one song](docs/screenshots/discover.png)

<p align="center">
  <img src="docs/screenshots/scores.png" width="67%" alt="Scores: how many plays were passed and how well at each level, from day to day, and the plays of each day">
  <img src="docs/screenshots/phone.png" width="31.9%" alt="The library on a phone">
</p>

Grooverr reads and writes the files of DeadSync. Of ITGmania, StepMania 5 and Project OutFox it only reads: your scores and hearts show, and you can search, listen and download.

## Keep it

The command above is enough to look around. [Install Grooverr](guides/install.md) has a Compose file and a service for systemd, with the settings, backups and upgrades. Your own server shows the same guide at `/docs/guides/install`.

**No songs yet?** Start with an empty folder, and say yes to the new song folder. The empty library then shows a prompt for your coding agent. It asks what you like
to play, proposes some packs, and gets those that you agree to.

Grooverr changes a pack only when you ask it to correct one, and it keeps the original.

## Thanks

Grooverr is built from parts of [DeadSync](https://www.deadsync.dance), a free dance game engine by [pnn64](https://github.com/pnn64).

The arrows of the preview are the noteskin Cel from [ITGmania](https://www.itgmania.com).

If you like Grooverr, [buy the author of DeadSync a coffee](https://www.buymeacoffee.com/PerfectTaste).

Thank you to [ArrowCloud](https://arrowcloud.dance) for an open API to track scores and popularity. It is how Discover knows what people play now.

Thank you also to the other sites that Discover asks: [ddrpad.com](https://ddrpad.com/pages/stepmania), [Etterna Online](https://etternaonline.com),
[ITG Packs](https://docs.google.com/spreadsheets/d/1F1IURV1UAYiICTLhAOKIJfwUN1iG12ZOufHZuDKiP48/edit), [itgcontent.net](https://itgcontent.net), [ITGdb](https://itgdb.net), [reenigne mirror](http://mirror.reenigne.net/simfiles/),
[Simfile Archive](https://simfilearchive.dev) and [StepManiaOnline](https://stepmaniaonline.net). If you like them, support them too.

## State

An upgrade can lose users, keys and settings when the database changes. Songs, playlists, hearts and scores are files of the game,
and stay.

Report bugs and ideas as an [issue](https://github.com/odsod/grooverr/issues). There is no promise that it is read or fixed.
The [board](https://github.com/odsod/grooverr/issues/views/MDQ6VmlldzQ2NzQz) shows what is next.

To work on the code, start with [`AGENTS.md`](AGENTS.md). The license is [GPL-3.0](LICENSE).
