---
date: 2027-01-01
sources:
  - https://github.com/Arrow-Cloud/arrow-cloud
  - https://github.com/florczakraf/boogie-stats
  - https://github.com/pnn64/deadsync
  - https://github.com/itgmania/itgmania
  - https://github.com/etternagame/etterna
---

# Play and score

What others call one time that somebody dances a chart, and what they call its result.

Method: read in the source. ArrowCloud at `662d497`, BoogieStats at `82a50e7`, DeadSync 0.6.1743, and the files `HighScore.h` and `Profile.h` of ITGmania and `HighScore.h` of Etterna on
2027-01-01.

## Result

- **ArrowCloud is the only one that defines both words, and it keeps them apart:** a play is what somebody did, and a score is a percentage that is calculated from it.
- **BoogieStats, GrooveStats and the games call the record itself a score.** One that counts them, or asks when, says "play" or "played" there too.
- Nobody uses "play" for a percentage.

## The words

| Source                            | One time that somebody dances                               | The result                           | How many, and when                                   |
| --------------------------------- | ----------------------------------------------------------- | ------------------------------------ | ---------------------------------------------------- |
| **ArrowCloud**                    | `Play`, with a `playId`                                     | `score`, one for each scoring system | `recentPlays`, "Total Plays"                         |
| **BoogieStats**                   | `Score`                                                     | `itg_score` and `ex_score`           | `plays` for each day, `most_played`                  |
| **[GrooveStats](groovestats.md)** | A score: `scoreSubmit`, `playerScores`                      | `score`                              | Not seen                                             |
| **DeadSync**                      | A score in a file: `LocalScoreEntry`, in `scores/local/`    | `score_percent`, `ex_score_percent`  | `played_at_ms`, `collect_recent_local_plays_in_root` |
| **ITGmania**                      | `HighScore`. It saves the best ones of a chart, and not all | `GetScore`, `GetPercentDP`           | `GetNumTimesPlayed`, `GetLastPlayed`                 |
| **Etterna**                       | `HighScore`                                                 | `wifescore`                          | Not looked at                                        |

## ArrowCloud

- Its `docs/game-primer.md` has a glossary for those who work on it:
  - Play: "One run through a chart that reached the results screen and was sent to Arrow Cloud."
  - Score: "A percentage (for example 98.76%) computed from a play's judgments."
  - Judgment: "How well one step was timed."
  - Session: "A run of plays with no gap of 2 hours or more between them."
- The model is the same. `Play` has a player, a chart, a time and modifiers. `PlayLeaderboard` has the score, the grade and the judgments of a play on one leaderboard. So one play has several scores, or none.
- The addresses too: `POST /v1/chart/{chartHash}/play`, and `/play/<id>` for the page of one.
- **Its pages are not strict.** They say "Recent Scores" and "Delete Score" for plays, and `/scores/recent` lists plays.

## BoogieStats

- `Score` has each play that was passed and sent, and not only the best. `is_itg_top` and `is_ex_top` mark the best of a player on a chart.
- So a `Score` there is a `Play` of ArrowCloud, with the scores as fields.
- Addresses and pages say score: `/scores/<id>`, "Latest Scores", "Scores: 12".
- **Its `Song` is a chart,** known by the chart hash.

## DeadSync

- It writes one file for each play, also if the player failed, and calls it a local score.
- The best plays of a machine are `MachineLeaderboardPlay`.

## Other words for the same things

| Thing                | ArrowCloud                | BoogieStats   | DeadSync and ITGmania |
| -------------------- | ------------------------- | ------------- | --------------------- |
| A person             | `User`, "player" in text  | `Player`      | Profile, player       |
| The steps of a song  | `Chart`                   | `Song`        | Chart, steps          |
| The music with steps | `Simfile`, "song" in text | Not there     | Song                  |
| How hard it is       | `meter`                   | `diff_number` | Meter                 |
| How a step was hit   | Judgment                  | Judgment      | Judgment              |
| The speed            | `musicRate`               | `rate`        | Music rate            |

## Not checked

- What the web pages of GrooveStats, and the site of Etterna, call one play.
