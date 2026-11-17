---
name: a-finding-about-the-description-is-closed-by-a-prw
date: 2026-11-09
section: how-we-build
state: in force
---

# A finding about the description is closed by a `prw` word, and PR Watch makes the edit (2026-11-09).

The fix session writes the new description or title to a file and says a `prw settled <id> no-code` word after it. PR Watch edits the PR through its one `Github` type. No session runs `gh pr edit`. A review session never hears fix work and never holds the PR from the fix session. `--folder` marks need a staged change.
Was (2026-11-03): the fix session edits the PR description or title with `gh pr edit --body-file` / `--title` (never `--base`), then says `prw reply <id> <text> --description`; no push.
Then (2026-11-09 15:41) the maintainer reopened it, because only PR Watch writes on GitHub (see "The code is one tree of types under `App`; each job has one owner"). The maintainer picked "Yes, only PR Watch writes (Recommended)". It deletes about 120 lines, which are the fix kind's `gh pr edit` exception and the `core/src/bodyedit.rs` marks. PR Watch then knows each edit itself, so it needs no mark to learn that a session made one. The build session's base and body steps in the `pr-implement` skill become `prw` words handled the same way. The card chat's own edits go through the same `Github` type. Queue item `session-github-words`.
Then (2026-11-11) built as `prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]`. The
session says it first, then `prw reply <id> <text> --description`. The word is the session's own PR only. A fix
session gets no `--base`, and `--base` is refused once the PR below merged (Auto-rebase sets the base then). The guard
refuses `gh pr edit` for every kind.
Then (2026-11-12 17:42) the maintainer picked "pr-edit for your session (Recommended)". A session of yours that holds the PR says `prw pr-edit` from its own shell, for the title and description only, never `--base`. Why: on a held PR it had no word that closes a description finding, so it ran `gh pr edit`.
Then (2026-11-12 17:42, own-session-description): `prw pr-edit` also takes a running session of yours that holds the
PR, for the title and the description. PR Watch still makes the edit, and `prw settled <id> no-code` then closes the
finding. `--base` stays with PR Watch's build session. Why: on orders #206 ORD-034-orders, a session the maintainer
opened, was refused `pr-edit`, `no-code` and `fixed` for a description finding, and edited with `gh`. The maintainer
picked "pr-edit for your session (Recommended)". Built by the item `own-session-pr-edit`.
