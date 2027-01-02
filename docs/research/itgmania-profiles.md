---
date: 2027-01-02
sources:
  - https://github.com/itgmania/itgmania
  - https://github.com/stepmania/stepmania
  - https://github.com/Simply-Love/Simply-Love-SM5
  - https://github.com/TeamRizu/OutFox
  - https://github.com/TeamRizu/outfox-wiki
  - https://github.com/pnn64/deadsync
---

# Profiles of ITGmania, StepMania and Project OutFox

## How this was found

| Game           | Version                            | Source read | Played here |
| -------------- | ---------------------------------- | ----------- | ----------- |
| ITGmania       | 1.3.0, with Simply Love            | Yes         | Yes         |
| StepMania      | 5.1, branch `5_1-new` at `7cbaff8` | Yes         | Yes         |
| Project OutFox | Alpha 0.5.0-pre043, its own theme  | Closed      | Yes         |

- Each game ran in a container without a network, with a made-up song and a made-up player. Keys were pressed by a script, so
  what was on the screen could be compared with the files. They agree.
- Five sets of files that others made public were read too: about 2,400 scores from ITGmania, StepMania 5 and StepMania 5.3, and the scores of a
  machine with OutFox. Nothing of them is here.
- The crate `deadsync-import` (commit `c0bff87`) read all scores of all of them. None failed.
- **Not tried:** a memory card, two players at one time, a rate other than 1 in our own plays, a compressed file, and Windows and macOS.

## Where

| Game           | Linux                                           | Beside the program, with `Portable.ini` |
| -------------- | ----------------------------------------------- | --------------------------------------- |
| ITGmania       | `~/.itgmania`                                   | Yes                                     |
| StepMania 5.1  | `~/.stepmania-5.1`                              | Yes                                     |
| Project OutFox | `~/.project-outfox`. `outfox-5.3` before 0.4.14 | Yes                                     |

- OutFox on [Windows and macOS](https://github.com/TeamRizu/outfox-wiki/blob/main/content/user-guide/config/folders.md): `%APPDATA%\Project OutFox` and `~/Library/Preferences/Project OutFox`.
- None uses the XDG folders.

| Path                                        | Has                                                                |
| ------------------------------------------- | ------------------------------------------------------------------ |
| `Save/LocalProfiles/<id>/`                  | One player. The ID is a number such as `00000000`, or any name     |
| `.../Editable.ini`                          | `DisplayName`, and `LastUsedHighScoreName` for the initials        |
| `.../Stats.xml`, or `Stats.xml.gz`          | Scores and totals. Compressed with `ProfileDataCompress=1`         |
| `.../Type.ini`                              | When the profile was made, and its place in the list               |
| `.../favorites.txt`, `.../Playlists/*.txt`  | Simply Love: hearts and playlists                                  |
| `.../GrooveStats.ini`, `.../ArrowCloud.ini` | **Login keys. Never open them**                                    |
| `Save/OnlineProfiles/*/GrooveStats.ini`     | OutFox. **Never open them either**                                 |
| `Save/MachineProfile/`                      | The same files for the whole machine. It is no person              |
| `Save/Upload/*.xml`                         | One file for each play, [if it is on](#all-plays-or-only-the-best) |

- `Stats.xml` appears only after the first play. Before that, a profile has no `Guid`.

## `Stats.xml`

```xml
<Stats>
<GeneralData>
<DisplayName>Ada</DisplayName>
<LastUsedHighScoreName>ADA</LastUsedHighScoreName>
<IsMachine>0</IsMachine>
<Guid>0123456789abcdef</Guid>
</GeneralData>
<SongScores>
<Song Dir='Songs/Pack/Song/'>
<Steps Difficulty='Easy' StepsType='dance-single'>
<HighScoreList>
<NumTimesPlayed>4</NumTimesPlayed>
<LastPlayed>2027-01-02</LastPlayed>
<HighGrade>Tier07</HighGrade>
<HighScore>
<Name>ADA</Name>
<Grade>Tier07</Grade>
<Score>116</Score>
<PercentDP>0.937400</PercentDP>
<Modifiers>m700, Overhead, 0.75xMusic</Modifiers>
<DateTime>2027-01-02 14:55:32</DateTime>
<TapNoteScores><Miss>0</Miss><W5>0</W5><W4>0</W4><W3>24</W3><W2>122</W2><W1>381</W1></TapNoteScores>
<HoldNoteScores><LetGo>1</LetGo><Held>127</Held><MissedHold>0</MissedHold></HoldNoteScores>
<Disqualified>0</Disqualified>
</HighScore>
</HighScoreList>
</Steps>
</Song>
</SongScores>
<CourseScores/>
<ScreenshotData/>
</Stats>
```

Shortened. The real one has more totals, `RadarValues`, `HitMine`, `AvoidMine`, `SurviveSeconds`, `MaxCombo` and the IDs of the player and the machine.

| Field            | Means                                                                                                             |
| ---------------- | ----------------------------------------------------------------------------------------------------------------- |
| `Guid`           | 8 random bytes as 16 characters. DeadSync makes a UUID of it, always the same (`profile_guid_from_itgmania_guid`) |
| `Dir`            | The folder of the song, in the tree of the game. It does not say which song folder                                |
| `NumTimesPlayed` | All plays, also those without a score here                                                                        |
| `Grade`          | `Tier01` is the best. `Failed` for a fail                                                                         |
| `PercentDP`      | The score of ITG, from 0 to 1                                                                                     |
| `Score`          | The points of the game. **Simply Love puts the number of white Fantastics here**                                  |
| `DateTime`       | **Local time, and no time zone**                                                                                  |
| `Modifiers`      | The rate is in it, such as `0.75xMusic`. Without it, the rate is 1                                                |
| `W1` to `W5`     | Fantastic to Way Off. In OutFox, Marvelous and down                                                               |

- **There is no EX score.** It could be counted from the judgments only if `Score` has the white ones, which is not sure for other themes.
- **The screenshots have a `HighScore` too.** They are copies, and not plays. Read only those in `SongScores` and `CourseScores`.
- A course is `<Course Path='Courses/Mine/two.crs'>`, with a `Trail` in place of `Steps`. Its path starts in the data folder.

### An edit chart

- It has two more attributes: `Description='My Edit'` and `Hash='0'`.
- **The hash says nothing.** The same chart had `0` in the profile, and another number in the file of a play after a restart. The song, the type and the description are what it is known by.

## All plays, or only the best

- `Stats.xml` keeps the best 3 scores of a chart (`MaxHighScoresPerListForPlayer`). Four plays gave a count of 4, and 3 scores.
- **`Save/Upload/` has each play,** as `2027-01-02 00000.xml`, with the same `HighScore`, the song, the chart, and `PlayerGuid` for who it was. It also has a `Guid`, which is an ID of the play.

| Game           | `DisableUploadDir` by default | So                                  |
| -------------- | ----------------------------- | ----------------------------------- |
| ITGmania       | `1`                           | Only the best, if nobody changed it |
| StepMania 5.1  | `0`                           | All plays                           |
| Project OutFox | `0`                           | All plays                           |

- With `DisableUploadDir=0` ITGmania writes them too. Tried. This starts at that time: older plays are not there.
- The time of a play is the same in both files. The name can be empty in `Upload`, also if it is in `Stats.xml`.
- A play where nothing was hit counts in `NumTimesPlayed`, and its file in `Upload` has no score in it.
- A play with autoplay is not saved as a score, says the source.

## Hearts and playlists

| Game                                   | Hearts                                                               | Playlists                                          |
| -------------------------------------- | -------------------------------------------------------------------- | -------------------------------------------------- |
| ITGmania or StepMania with Simply Love | `favorites.txt`                                                      | `Playlists/*.txt`, `Other/Playlists/` of the theme |
| Without it                             | None                                                                 | None                                               |
| Project OutFox                         | `<FavSongs>` in `GeneralData` of `Stats.xml`, as `/Songs/Pack/Song/` | None found                                         |

- All are for a song, and never for one chart.
- **`favorites.txt` has one `Pack/Song` on each line.** The first heart makes a file with only that line. Later, Simply Love adds a line `---Ada's Favorites` before it, and an empty line.
- A line that starts with `---` starts a section. A line `Pack/*` is all songs of the pack.
- **A public set of playlists has `Pack\Song`, with a backslash.** So both must be read.

## How OutFox differs

The same tree, and the same file with these differences:

- **The name of the type:** `StepsType='StepsType_Dance_Single'` and `ChartType='dance_single'`, where the others have `dance-single`. So the function of `deadsync-import` that finds a chart
  does not find it, until the name is changed.
- **Each chart has `MD5Hash`.** It is the MD5 of the notes as they are in the simfile, without spaces at both ends. Found by trying, for one `.sm` chart. It is not the hash of GrooveStats or DeadSync.
- **With a heart, the file is not valid XML:** the element is named `<0>`. A strict parser refuses the whole file. That of `deadsync-import` reads it.
- `ProW1` to `ProW5` are 0 if that mode is off. StepMania 5.3, which came before OutFox, has them too, and still wrote `dance-single`.
- Its source is closed and it is an alpha, so a later version can change any of this.

## What this means for a reader

1. Read `Save/Upload/` first, and then `Stats.xml` for what is not there. The same player, chart and time is the same play.
2. Ask for the time zone, because no file has it.
3. Find a chart by the song, the type and the difficulty, and an edit by its description too.
4. Use the XML parser of `deadsync-import`, and not a strict one.
5. Never open the files with login keys, and never write `Stats.xml`: the game writes all of it again after a play.
