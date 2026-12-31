---
status: accepted
date: 2026-12-31
---

# ADR-0043: Rate a chart from the movement of the feet

## Context

- Each game and pack has its own scale of levels, so levels of a mixed library cannot be compared.
- `matrix_rating` of DeadSync rates only streams.
- [itg-3d-dancing-bot](../research/itg-3d-dancing-bot.md) (MIT) works out where each foot lands, and rates a chart from that with a short formula.
- `rssp` already works out which foot takes each arrow, as the game does ([ADR-0007](0007-build-on-deadsync.md)).

## Decision

**The feet come from `rssp`, the formula from itg-3d-dancing-bot, and the weights are our own.**

- **The field is `Chart.Stats.movement_rating`,** on the scale of ITG: 12.0 to 12.99 is a 12. It is beside the level and never replaces it.
- **It is not set if we cannot trust it:**
  - for all steps types but `DANCE_SINGLE`;
  - below 7, where the rating agrees less with the levels;
  - if `hand_share` is 0.1 or more, because such a chart is most often for a keyboard.
- **It is for packs with different scales.** Between charts of one scale, a difference of less than one level says little
  ([research](../research/itg-3d-dancing-bot.md#what-a-difference-means)).
- **Above level 20 it is less exact,** and that is fine. It is still set there.
- **It says only how hard the movement is.** Not how hard a chart is to read, to time, or to score well on.
- **It is worked out when a song is read,** in the refresh of the library. There is no worker and no table for it.
- **A new formula or new weights raise the number of the reader** ([ADR-0026](0026-database-migrations.md#the-index)), so that all charts have ratings of the same kind.

### A crate of its own

- The formula, the weights and the script that makes them are in the crate `movement-rating`. It has the MIT license and the notice of the original, and the image has that notice too.
- It knows only landings: when, which foot, where, and on which panels. `grooverr-deadsync` makes them from what `rssp` says, and decides when the rating is not set.
- It uses no other crate, so another program, such as `rssp`, can take it as it is.

### The weights

- They are fitted to the levels of packs that are known for good levels, for technique and for stamina. DDR packs are not among them, because their scale is another one.
- They are tested on packs that the fit has not seen. The script says which packs are for what, so that others can repeat it with their own copies.
- The repo has the weights, and no simfiles or measurements of them.

## Alternatives considered

### Port the whole of itg-3d-dancing-bot

- Perhaps better for charts with much technique. But it is a second opinion on which foot takes an arrow, a large solver to keep up with, and so slow that it needs a worker of its own.

### Run the original beside the server

- No port. But the image would need Node, and the work would still be slow.

### Wait until `rssp` has a rating

- Then the game shows the same number. Nobody has planned it. The crate is made so that it can move there.

### Only the speed of the feet

- Simpler, and not far behind. But it does not see brackets and footswitches, and it was less exact in our test.

### Correct the level of each pack by its scale

- Nobody says which scale a pack has, and a pack can have several.

## Consequences

- Our numbers differ from those of the original.
- Each song is analyzed two times when it is read, because the reader of DeadSync does not pass on the feet.
- A wrong foot in `rssp` gives a wrong rating.
- A new version of `rssp` can change the ratings, so an update of the pin also needs the test of the accuracy.
