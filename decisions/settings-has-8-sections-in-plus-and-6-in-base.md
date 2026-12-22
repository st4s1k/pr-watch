---
name: settings-has-8-sections-in-plus-and-6-in-base
date: 2026-12-15
section: product
state: in force
---

# Settings has 8 sections in Plus and 6 in base PR Watch (2026-12-15).

Settings shrinks from 14 sidebar sections to 8 in `PR Watch Plus` and 6 in base `PR Watch`, with no features or `config.json` keys removed.

- `General` combines Appearance, Checking, Updates, and the old `Advanced` page (logs, merged-PR retention, and checkout-only update branch sit inside its `Advanced` fold).
- `Accounts` combines GitHub and Jira sign-in (GitHub only in base `PR Watch`).
- `Repos & rules` keeps Repos and Reference repos on top, and folds Rules, Groups, Team presets, and Effective settings cleanly underneath.
- `Reviews` takes teammates' PR switches from `Automation`, plus level and cap fields (workers, timeouts, conflicts, and check switches sit in `Advanced`).
- `My PRs` (Plus only) takes the My PRs switches from `Automation` beside merge method (workers, replies, and conflicts sit in `Advanced`).
- `Tickets` (Plus only) takes the ticket switches from `Automation` beside Jira moves and open groups (limits and folder sit in `Advanced`).
- `AI provider` holds provider choice, fallback toggle, Review skills, and `Your instructions` on top. Its collapsed `Model per kind` fold holds the 13 model pickers moved from Reviews.
- `Shortcuts` stays as is.

Old section jumps (`automation`, `checking`, `updates`, `appearance`, `github`, `jira`, `advanced`) map to their new section so no link breaks. This updates `Settings is in sections with a sidebar`.

Why: On 2026-12-15, the maintainer asked whether Settings is too complex. They agreed to group 14 tabs into 8 clear ones, remove 1-field tabs, and fold the 13 model pickers under AI provider.

Then (2026-12-15, inner layout): Each setting uses a two-column row. The label and one short subtitle sit on the left, and the control lines up on the right. Extra caveats move into an info hover tooltip. `Repos & rules` splits into a `Repos | Rules | Groups & presets` sub-strip and drops repeated `Auto review` text on every repo row. `Tickets` puts everyday switches first and folds `Jira moves` below; `AI provider` puts Sign-in, provider choice, and `Your instructions` on top and folds `Model per kind` and `Skills & hooks` below.

Then (2026-12-22): only the name shares its line with the control. The subtitle stands under both, over the whole width. The buttons of a token stand under its field.

Then (2026-12-15, moved here on 2026-12-22): there is no Title setting. Notifications always say "PR Watch", and a `title` left in `config.json` is ignored.
