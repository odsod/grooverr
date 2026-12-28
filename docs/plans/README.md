# Plans

A plan holds what is temporary: open questions, proposals to confirm, order of
work and progress. An ADR holds the lasting design. A PRD holds what a player
sees.

- One file per plan: `YYYY-MM-DD-<slug>.md`. The date is the day it was made.
- Header: Status (`Draft`, `Active`, `Done YYYY-MM-DD` or
  `Dropped YYYY-MM-DD`) and Design (links to PRDs and ADRs).
- Sections: Goal, Scope, Steps, Open questions, Done when, Progress log.
- Answer a question → write the answer in its PRD or ADR, then remove it from
  the plan and add a line to the progress log.
- A plan never holds design that its ADR lacks.
- Delete a plan 60 days after it is Done or Dropped. Git history keeps it.
