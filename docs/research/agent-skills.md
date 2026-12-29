---
date: 2026-12-29
sources:
  - https://agentskills.io
  - https://github.com/cloudflare/agent-skills-discovery-rfc
  - https://github.com/vercel-labs/skills
  - https://github.com/vercel-labs/agent-browser
---

# Agent Skills

- Site: https://agentskills.io (read 2026-12-29). A format for instructions that an agent loads when a task needs them.
- A skill is a folder with `SKILL.md`: `name` and `description` in YAML, then Markdown. `scripts/`, `references/` and `assets/` are optional.
- An agent reads only the name and description at start, the whole `SKILL.md` when it uses the skill, and other files when it needs them.
- `name` is the name of the folder, with lowercase letters, numbers and `-`. `description` has at most 1024 characters.

## Discovery on a server

- [Draft 0.2.0](https://github.com/cloudflare/agent-skills-discovery-rfc) of 2026-03-12, by Cloudflare. It is not an accepted standard.
- `/.well-known/agent-skills/index.json` has `$schema`, and for each skill `name`, `type`, `description`, `url` and `digest`.
- `type` is `skill-md` for one file, or `archive` for a skill with more files. `digest` is the SHA-256 of what `url` gives, and a client must check it.
- [`npx skills`](https://github.com/vercel-labs/skills) reads this index, also over plain HTTP. Method: its source at commit `f58cf8a2`,
  `src/sources/wellknown.ts`. We did not run it.

## How a skill stays new

- [`agent-browser`](https://github.com/vercel-labs/agent-browser) 0.45.1 installs a skill that only says to run `agent-browser skills get core`. The
  program has the real instructions inside, so they always fit its version.
- It keeps the two apart: `skills/` is what gets installed, and `skill-data/` is what the program shows.
- Method: we ran `agent-browser skills` and read the files of the package.

## Not checked

- Which agents read the index by themselves, without a tool that installs the skill.
