---
status: accepted
date: 2026-12-29
---

# ADR-0031: Documentation for agents

## Context

- An agent gets the address of a server and a key. It must find out what Grooverr can do, and how to call it.
- The schema is enough to use the API ([ADR-0013](0013-api.md#principles)), but the server does not show it. An agent has only
  `curl`, and not the repo.
- An agent finds a tool by its [skill](../research/agent-skills.md). A skill is installed as a copy, so what is in it gets old, and each
  release of Grooverr can change the API.

## Decision

**The server explains itself. What is installed only says where to look.**

| Layer             | Says                                | Lives                    | Can get old |
| ----------------- | ----------------------------------- | ------------------------ | ----------- |
| **Skill**         | When to use Grooverr, and `/docs`   | Installed with the agent | Yes         |
| **Guides**        | How to do a task with several calls | In the server            | No          |
| **API reference** | Each method and type                | In the server            | No          |

### One thin skill

- `skills/grooverr/SKILL.md`, in the format of [agentskills.io](https://agentskills.io/specification). There is one skill, so there is one
  thing to install.
- It has only what stays true: what Grooverr is for, the variables `GROOVERR_URL` and `GROOVERR_API_KEY`, and that `/docs` comes first. It
  names no method and no guide.
- **The server offers it** at `/.well-known/agent-skills/index.json`, the draft standard for this. So a tool such as `npx skills` can install it
  from the address of the server. It can be installed from the repo too.

### Guides

- `guides/<task>.md`, such as how to suggest songs, or how to find and download a pack. The program has them inside, and serves them at
  `/docs/guides/<task>`.
- **A guide says what the schema cannot:** which calls, in which order, and what to ask the person first. Each step links to one
  page with its methods, and does not repeat their fields.
- They are not in the folder of the skill, because a tool would install them with it as copies.

### API reference from the schema

```mermaid
flowchart LR
  proto["proto/*.proto"] -- "buf build" --> binpb["grooverr.binpb"]
  binpb -- "comments" --> render["Renderer"]
  schema["Schema in the server"] -- "types, roles, paths, rules" --> render
  render --> page["/docs/ListSongs"]
```

- **The server writes each page from the descriptors of the schema,** when it is asked for. No page is generated into the repo.
- **It uses the same `Schema` that checks the calls.** So a page and the server cannot disagree about a role, a path or a rule.
- The descriptors in the generated code have no comments. So `buf build` also writes `grooverr.binpb`, with the comments. The program has it inside.
- **`grooverr.binpb` is in git,** as all generated code is ([ADR-0023](0023-protobuf-schema.md#files)). It is binary: the review is of the
  `.proto` files, and `check:generated` proves that it fits them.

| Page                         | Has                                                                            |
| ---------------------------- | ------------------------------------------------------------------------------ |
| `/docs`                      | How to call and read errors, the guides, and each service in one line          |
| `/docs/ListSongs`            | A method: its address, role, request and answer, with all types that they need |
| `/docs/Song`                 | A type with all its fields, and the methods that take or return it             |
| `/docs/SongService`          | A service with its comment, and each method in one line with its role          |
| `/docs/guides/suggest-songs` | A guide                                                                        |

- **Three steps lead to a call:** `/docs` to choose the services, their pages to choose the methods, and the pages of the methods to call them. At
  each step an agent reads only what it needs to choose.
- **The steps are those of the schema:** service, method and type. There are no groups that the schema does not have.
- **The first sentence of a comment is for choosing.** That of a service says what an agent can reach with it, and that of a method when to use it and not its
  neighbour. A page above shows only this sentence.
- **One page is enough for a call.** It has all types of the request and the answer, so an agent does not follow links.
- **Several names give one page,** such as `/docs/ListSongs,AddPlaylistSong`, with each type once. That is why a guide has a page for each step: one for the whole guide is over 40 KB.
- **A name can be written in many ways:** `ListSongs`, `SongService/ListSongs`, or the address of the call. An unknown one gives an error with the nearest name.
- **All pages are Markdown,** short and without decoration, because an agent pays for each word.
- **A page that is not clear is corrected in the comment of the schema.** The renderer has no text about a single method. Only the start of
  `/docs`, which says how to call, is written by hand.
- **An error leads to its page:** if a field or a method is wrong, the message names the page that helps.
- **`/docs` also says where to report a problem,** so an agent that has only the server can file an issue. It asks the person first, because issues
  are public.

### Types as TypeScript

**A page shows types as TypeScript interfaces,** because models know them well, they are short, and they describe the JSON that is really sent. Protobuf describes
the binary form.

```ts
/** `packs/{pack_id}/songs/{song_id}` */
type SongPath = string;

/** One line of a playlist. */
type PlaylistSectionEntry = {
  /** The title of `song`. Not set if it is unresolved. */
  readonly displayName?: string;
} & (
  | {
      /** A song. */
      song: SongPath;
    }
  | {
      /** Set in place of `song` if the library has no such song. ... Must be one line. */
      unresolvedSong: string;
    }
);
```

- **What TypeScript can say, it says.** The comment says the rest, in words. There are no tags of our own, such as `@minimum`.

  | Schema                              | TypeScript                                                                                |
  | ----------------------------------- | ----------------------------------------------------------------------------------------- |
  | `oneof`                             | A union, so nobody sets two                                                               |
  | Enum                                | A union of its values, each with its comment. Never the value 0                           |
  | Path                                | An alias with its pattern, such as `SongPath`. `string` if it can be of several resources |
  | Can be left out, also an empty list | `?`                                                                                       |
  | 64-bit number                       | `string`, as it is in JSON                                                                |
  | A type inside another               | One name from both, such as `PlaylistView`                                                |
  | A rule                              | Its `message`, or a short text for a standard rule, such as "0 or more"                   |

- **An enum with more than 10 values is short outside its own page.** The page shows its values without their
  comments and ends the comment with "What each means: /docs/<Name>.". Its own page has the comments. An agent pays
  for each word.
- **A type is the same in a request and in an answer.** A page shows both, so a second type would only repeat the first. An output only field is `readonly`: the server sets it, and
  ignores it in a request. `/docs` says so once.
- **A field has one name in a page:** `displayName`, as in the answers. The comments of the schema say `display_name`, so the renderer changes each name of a field in
  backticks, also in the examples of a filter. The server takes both.
- **The renderer never shortens the comment of a method, a type or a field.** Only a list of services or methods takes the first sentence. If a page is too long, or says a thing twice, the comment in the schema is corrected.

### No login

- `/docs` and `/.well-known/agent-skills/` need no login. They say what is in the public repo, and nothing about this server or its users. Tools that install
  a skill send no key.

### Checks

- A test renders every page. It fails for a type without a comment, a rule that the renderer cannot describe, or a link that leads nowhere.
- The same test has a limit for the size of a page, which can only be made lower without a reason.
- A test sends the examples of a filter as the page shows them, and not only as the schema has them.
- A snapshot of a few typical pages shows a change of the format in the review.
- A test compares the index of skills with the files, and each guide names only methods that exist.
- **By hand, after a change of the renderer:** the TypeScript compiler accepts the types of all pages. It comes into the gate with the web page, which needs it too.
- **By hand, before a release that changes the guides or the format:** an agent that knows nothing but the skill gets real tasks on a test server. We count its calls
  and mistakes, and correct the comment or guide that misled it.

## Alternatives considered

### Types as `.proto` files, or as JSON Schema

- `.proto` is the source, but its names and types are not those of the JSON, so an agent must translate. JSON Schema is exact, but much longer, and it says a union or a
  path less clearly.

### A second type for requests, without the output only fields

- A request then has only what can be sent. But each type needs a side, and the page gets longer, because the answer has the whole type anyway.

### Rules as CEL in the page

- Exact, but an agent must work out what a pattern or a comparison with the number of an enum means. Each rule has a message in words already.

### All methods on `/docs`

- One page less to read. But an agent sees about 90 methods before it knows which part it needs, and in a test one of two agents read about 40 pages of the reference to use about 20 methods.

### Groups of services, such as Library and Discovery

- Shorter to look through. But the schema does not have them, so they would be a second structure to keep. The list of services is short enough without them.

### Reflection of gRPC

- A standard, and tools such as `grpcurl` know it. But it is a stream in both directions with binary descriptors, which an agent with `curl` cannot
  read. It can be added beside this one if a tool needs it.

### Markdown generated into the repo

- Each page would be in the review. But it needs a second program that reads the schema, and its pages repeat what the `.proto` files show.

### The descriptors as text

- Git can compare them. But they are much larger, and one new line in a comment changes the line numbers of all that is below it. The `.proto` files show the same change better.

### An OpenAPI file

- A standard, and many tools read it. But it is one large file, and an agent needs one method. The roles, paths and rules of our own options get lost on the
  way. We do not generate one: a client in another language can be made from the `.proto` files.

### One skill for each task

- An agent finds the task by the skill alone. But each one must be installed, and a new one reaches nobody by itself.

### All documentation in the skill

- It works without a server. But it is old after the next release, and nobody notices.

### A command line tool that has the skills, as `agent-browser` does

- Right for a tool that is installed anyway. Grooverr is a server, and `curl` is enough to call it.

## Consequences

- The comments in the schema are the product that agents read. A review of the schema is also a review of the documentation.
- An agent reads before its first real call: the index, a guide and the pages of about ten methods or more.
- Guides are new text to keep correct. A test finds a wrong name of a method, but not bad advice.
- The `skills` index follows a draft, which can change.
