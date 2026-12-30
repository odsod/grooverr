---
date: 2026-12-28
sources:
  - https://simfilearchive.dev
---

# Simfile Archive

- Site: https://simfilearchive.dev (checked 2026-12-28; nothing downloaded)
- Hosts packs that are free to share, and shows the license of each. 8 packs with
  328 songs.

## Catalogue

`GET https://simfilearchive.dev/catalog.json`

- Fields for each pack: `id`, `name`, `hosted`, `license`, `source`, `songs`,
  `file`, `bytes`, `sha256`.
- Files are `.zip`, `.smzip` and `.rar`.
- The catalogue has a date on which it expires.
- `robots.txt` disallows `/files/`, where the packs are.

## The archives (2026-12-30)

From the list of files at the end of each archive. Nobody opened the `.rar` files.

| Pack               | What is in it                                            |
| ------------------ | -------------------------------------------------------- |
| L-TEK originals    | `Pack/Song/`                                             |
| Sockmania          | `Pack/Song/`                                             |
| StepMania 5        | `Pack/Song/`, and a loose `UPSTREAM-README.md` beside it |
| StepMix 1.0        | `Songs/Pack/Song/`, and a loose `smzip.ctl`              |
| Club Fantastic     | Two packs, each `Pack/Song/`                             |
| StepMix 2, 3 and 4 | `.rar`                                                   |
