---
name: calm-lists-and-detail-on-demand-across-the-app
date: 2026-12-15
section: product
state: in force
---

# Lists stay calm by default and Detail opens on demand with folded sections (2026-12-15).

Fresh installs open onto a full-width list with `Detail` closed (`right_top.open = None`) and the right icon rail icon-only (`right_labels = false`). Saved user layouts still keep any panel pinned open.

`PR reviews` rows use airier 52 px two-line rows with four fields. Line 1 holds the state dot, title, CI mark, one status pill, and the row `Detail` button. Line 2 holds `repo #num · author · age` and at most one short blocker badge (`Conflict` or `CI failed`). Line counts and verbose prose move to hover and `Detail`.

`My tickets` keeps subtasks cleanly indented and folds inline Plan bullets into one clickable `Plan · N items` line with compact progress marks.

`Detail` opens on demand (double-click, row `Detail` button, or rail icon). It leads with the stage strip (`Queued → Review → Changes asked / Approved → Merge` on others' PRs, `Review → Fix → Push → Merge` on My PRs) and active blockers or `Needs your answer` cards. Secondary blocks (`Description`, `Plan`, `Reviewers`, `Linked PRs`, `Decisions`, `Comments`, `Settled`, `Automation`) start collapsed into one-line summary folds.

Why: On 2026-12-15, a teammate reviewing PR Watch cold called the default screen overloaded compared with GitHub Actions. The maintainer approved the before/after egui mockups (`~/.pr-watch-dev/mockups/calm-pr-reviews-detail/sheet.png` and `~/.pr-watch-dev/mockups/calm-my-tickets-detail/sheet.png`) with "go".
