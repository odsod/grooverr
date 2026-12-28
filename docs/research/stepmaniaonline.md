# StepManiaOnline

- Site: https://stepmaniaonline.net (studied 2026-12-28)
- Method: DeadSync's `docs/content-browser.md` and source
  ([commit](deadsync.md)), and one download of the catalogue.

## Endpoints

From DeadSync's documentation. We tested only the catalogue.

| Path                    | Gives                               |
| ----------------------- | ----------------------------------- |
| `/api/packs`            | The catalogue as CSV                |
| `/api/packs/datatables` | Banners, dates, chart types         |
| `/api/search`           | Search by charter and song title    |
| `/pack/<id>`            | A pack's page                       |
| `/download/pack/<id>/`  | The pack as a zip. Byte ranges work |

- The catalogue has 10,145 packs with: ID, name, song count, size, sync, type,
  substyle, minimum version.

## Load on the site

**Every request to `/download/pack/<id>/` counts as a download, `HEAD`
included.** DeadSync's rules:

- Fetch only after a person asks for it. Never send `HEAD`.
- Put byte ranges in as few requests as possible.
- Two reads of one pack wait for each other.
- A preview costs one to three requests. A single song costs one.

Each installation of grooverr adds load to the site.

## Keyboard packs

| Type in the catalogue | Packs |
| --------------------- | ----- |
| `pad`                 | 3,002 |
| `keyboard`            | 2,383 |
| `itg`                 | 2,242 |
| `None`                | 2,130 |
| `ddr`                 | 233   |
| `mixed`               | 155   |

- According to DeadSync, the site stopped setting types years ago. For packs
  with no type, "Rip Packs" uses two more signs:
  - the name, such as "chordjack";
  - the Expert chart: hands in one row of twenty or more, or jumps in nearly
    half of the rows at 7 notes per second or more. None of 70 sampled pad
    charts crossed a limit.
