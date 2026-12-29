---
date: 2026-12-28
sources:
  - https://github.com/tillvit/smeditor
---

# SMEditor

- Repo: https://github.com/tillvit/smeditor @
  `bff17f0839109acd5dbcbe6f2febca7002f3f20c` (studied 2026-12-28 by reading the
  source; not run). License: MIT.
- A chart editor and viewer that runs in the browser. TypeScript and PixiJS 7,
  about 64,000 lines, with its own simfile parser.

## Use as a viewer in another page

- The address can take `url` (a simfile), `chartIndex`, `chartType` and `flags`. The
  flags hide the menus, force view mode and start playing.
- We found no way for the page around it to control it, such as to seek or to change
  the chart without a reload.
- Not checked: how it works on a phone.
