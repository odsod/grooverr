# Start a library

From an empty library to the first songs that a person likes, in one conversation.

## 1. Get a key

If `GROOVERR_API_KEY` is set, use it. Else make a key with the program of the server, if you are on the same computer. It needs the name that the person logs in with, and a name for you.

Send the key into a file, so that it does not show in your output. Never print it, and never ask the person to paste a key or a password.

```sh
umask 077 && mkdir -p ~/.config/grooverr
docker exec grooverr grooverr create-api-key alice "Laptop agent" > ~/.config/grooverr/api-key
export GROOVERR_API_KEY="$(cat ~/.config/grooverr/api-key)"
```

- The first `grooverr` is the name of the container. `docker ps` shows it.
- With systemd, the command is `sudo -u grooverr GROOVERR_CONFIG_DIR=/var/lib/grooverr grooverr create-api-key alice "Laptop agent"`.
- If you have a file with a key from before, use that one.
- If there is no user yet, begin with the guide "Set up Grooverr" (`/docs/guides/set-up`).
- If you are on another computer, ask the person to make a key with the role Editor in Settings, under "Account", and to save it in that file.

## 2. Look at the library

Page: `/docs/ListSongFolders,ListSites`

Call `ListSongFolders`. If there is none, do step 4 of the guide "Set up Grooverr" (`/docs/guides/set-up`) first. It needs the role Admin: with another role, ask the
person to do it in Settings, under "Games and songs".

For each song folder:

- `writable` is not true: nothing can be downloaded to it. If it is so for all, tell the person, and see the guide "Install Grooverr" (`/docs/guides/install`).
- `problems` has something: download nothing. `WRONG_DIRECTORY` means that the packs are probably in another folder. Tell the person what `message` says, and wait until it is corrected.
- `songCount` is not 0: there are songs already. Tell the person how many, and ask if they want more.
- If several can be written, ask the person in which one the new packs must be. Each download names its `song_folder`.
- `freeBytes` is the space on the disk. Never plan to use all of it.

Then call `ListSites`. **While one has the `state` `INITIALIZING`, do not search.** It is being read, which takes some minutes after the first start, and until then packs have
no levels, tags or step artists, or wrong dates. Ask the person your questions in the meantime. If one is `SUSPENDED` or `FAILED`, go on without it, and say so.

## 3. Ask the person

Ask these together, in a few words, and nothing that you can look up:

- What do they like to play? Music, artists, or a kind, such as stream or technical. "I do not know" is a good answer: then take what people play most now.
- At which levels? A person who is new starts at 1 to 4.
- One pad or two? That is singles or doubles.
- How much space can the songs use?
- If there is little space: do they want the videos behind the songs? Without them, an Admin can first call `UpdateLibrary` with `videosKept` `false`. The game then shows a picture.

## 4. Propose some packs

Page: `/docs/ListPublications,ListPublicationSongs,GetRelease`

Find them as in step 2 of the guide "Find and download songs" (`/docs/guides/find-and-download`).

- **For a kind of music, search for words,** with all its names in one call, such as `search("eurobeat") || search("italo")`. Tags are about the steps and not about the music.
- `chartCount()` counts charts, and one song can have several in the range. It leaves out the packs without known levels, which are most of the less played ones.

- **Propose three to five packs,** and not all that fit. A person can ask for more when they have played these.
- Only for those that you want to propose, call `GetRelease` with the first of its `releases`, for `sizeBytes`. It is the size of the download, and the songs can need more space when they are unpacked.
- Show a list with the name, why it fits, how many songs it has, the levels and the size, and the sum of the sizes. Say which sizes are not known.
- **Keep the sum well below the space that the person gave.**

**Wait for a yes.** Download only the packs that the person agreed to.

If you may not download them yourself, say so, and do not ask for files. Give the person a link to each pack on the page, where they press "Get": `/discover?show=packs&q=` with the name after it.

## 5. Get them

Page: `/docs/BatchCreateDownloads,ListDownloads`

Call `BatchCreateDownloads` once with all of them, and follow them with `ListDownloads`. For one that fails, see step 4 of the guide "Find and download songs" (`/docs/guides/find-and-download`).

## 6. Show what is there

Page: `/docs/ListCharts`

Tell the person which packs came and which did not, and name two or three songs at their level to start with: `ListCharts` has the levels. They can hear them and see their arrows on the page.

The game shows new songs at its next start, or after "Reload Songs/Courses" in its menu. Offer to make a playlist with the first songs: see the guide "Suggest songs" (`/docs/guides/suggest-songs`).
