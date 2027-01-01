---
status: accepted
date: 2027-01-01
---

# ADR-0049: Signs in the top bar

## Context

- Some things go on, or go wrong, whatever page is open: a download, or a site that has changed.
- Until now, only Discover showed the downloads. What a person must correct was a dot on the name of the user, without a word about what it is.
- The top bar is small, above all on a phone, and it is there on each page. What moves or is red there takes attention from the content.

## Decision

**Beside the user are signs for what goes on in all of Grooverr. Each is a gray icon, and a press opens a panel with more.**

| Sign                | Shows                   | Is there                                                                   | Its panel has                                                            |
| ------------------- | ----------------------- | -------------------------------------------------------------------------- | ------------------------------------------------------------------------ |
| **Downloads**       | How many are at work    | Always, because it also takes a zip file                                   | The list, with progress, stop, clear and retry, and the choice of a file |
|                     | A red dot if one failed | For those who can correct it: Editors and Admins                           |                                                                          |
| **Background work** | Nothing more            | Only while Grooverr reads the library or a site ([ADR-0050](0050-jobs.md)) | What goes on, what was done before, and the way to all of it             |
| **Health**          | A red dot               | Only for an Admin, and only if something is wrong                          | What is wrong, what to do, and the way there                             |

### Rules for a sign

- **It is about all of Grooverr,** and not about the page that is open.
- **The only color is a small red dot,** which says that this person must do something. All else there, also the user, is gray. Several colors beside each other are
  noise, and a red number beside another number reads as one number.
- **The dot is only for who can correct it.** For others it would stay, and they could do nothing.
- **A thing counts in one sign.** A download that failed is a health issue in the API, so that an agent finds all with one call. The page counts
  and lists it only in Downloads.
- **How many are wrong is in the panel,** and in the words for a screen reader.
- **Nothing tells good news.** A download that is done takes its number away, and no message comes up.
- **The panel is a short look, and the page stays behind it.** What needs more room has a page in the settings, and the panel leads there.
- **A screen reader gets the same** as words, such as "Downloads, 2 at work, 1 failed".
- On a phone, the signs are there too, and the user is only an icon.

### What goes away

- The button for downloads in Discover. The button "Get" stays the progress of its own pack ([ADR-0033](0033-places-and-patterns.md#changes)).
- The dot on the user. Health stays in the menu of the user, because its sign is not there when all is well.

## Alternatives considered

### A bell with messages

- One place for all news. But it asks for attention when nothing needs a person, somebody must mark messages as read, and they are still there when the cause is gone.

### One sign for all

- It needs the least room. But a download at work is normal, and a full disk is not. One number for both says nothing.

### Downloads as a fifth place

- It has room for a long history. But a phone has room for five places at most, and a person looks at downloads for a moment, while they do something else.

### A bar at the bottom, as in an editor

- Much room on a computer. But on a phone the places are there, and the preview plays there.

### A sign for each site that is read, or for what others did

- Sites are read each day without a person, and Discover says it where it matters. What others did is in the activity.

## Consequences

- A new sign needs a reason, because a phone has room for only a few.
- A Member does not see that something is wrong with the server.
- A page that must show its own state, such as the songs of a pack that is read, still does that itself.
