# buf

- Site: https://buf.build. Tools for protobuf schemas.
- Tested 2026-12-28 with version 1.76.0. All of the below runs on one's own machine without an
  account.

| Command        | Does                                                             |
| -------------- | ---------------------------------------------------------------- |
| `buf lint`     | Checks names, structure and comments. Plugins can add rules      |
| `buf breaking` | Compares with an older schema, and names each change that breaks |
| `buf format`   | One layout for all files                                         |
| `buf generate` | Makes code and documents with plugins                            |
| `buf curl`     | Makes a call with the names from the schema                      |

- `buf breaking` with `WIRE_JSON` found a renamed field and a changed type, with file and line.
- `buf-plugin-aep` from the [AEP linter](https://github.com/aep-dev/aep-monorepo) runs inside
  `buf lint` and has about 160 rules. Some expect REST paths (`google.api.http`), and must be off
  for Connect.
- One rule of buf's `STANDARD` set disagrees with AEP: buf wants `GetSongResponse`, AEP wants the
  song itself.
- The registry of buf (BSR) is a service. We do not need it.
