---
name: app-usage-has-the-week-day-5h-chart-and-pace-gate
date: 2026-12-15
section: product
state: in force
---

# The app usage pane has the week, day and 5h chart and pace gate across all editions (2026-12-15).

PR Watch's own Usage pane shows the same interactive chart and pace gate as the devboard. It ships in PR Watch, PR Watch Plus, and PR Watch (Dev).

It works for every active subscription source (Claude Code, Antigravity Claude, and Antigravity Gemini). The gate pauses only PR Watch's own background passes. It never holds your own sessions.

The `Week`, `Day`, and `5h` views show total plan use split into `PR Watch` and `Your sessions`. The controls include `Whole week`, `Workdays`, and `Calendar`, plus `Follow the week's line`, `Ahead at most`, `Spend now` until a set time, `Corner`, and `Resume` gap. Hard `Stop PR Watch when I'm at` week and 5-hour safety caps stay, and Claude Code keeps its opt-in `Read my plan's usage` toggle.

Shared chart and gate widgets live in `crates/ui/`. Both `crates/window` and `dev/board-window` use them without copy-pasting (`crates/` never depends on `dev/`).

Why: the maintainer, 2026-12-15: "also there's no usage control, similar to dev tools, for the app itself, should be in all editions", then "I mean the chart with all the cool stuff foor managing usage".
