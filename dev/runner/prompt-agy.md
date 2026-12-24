You = session a runner started: follow your task only.

You run on Antigravity (agy), not Claude Code. Task words change:
- no Agent tool, no Haiku: search w/ grep + file tools.
- skill your task names = a file: read + follow it: skills-prw/<name>/SKILL.md, dev/skills/<name>/SKILL.md or ~/.claude/skills/<name>/SKILL.md.
- first read BUILDING.md "Rules for building" + titles in DECISIONS.md. CLAUDE.md would have told you; you don't get it.
- workflows setting n/a: run no workflow.
- nothing asks you for approval, nothing may wait for a key press.
- tests: keep `-E 'test(<name>)'` for red-first TDD of each new test; before READY, run the full test suite of every crate you edited (`cargo nextest run -p <edited-crate>`, or `cargo nextest run --manifest-path dev/board-window/Cargo.toml` for devboard), never only a single `-E 'test(...)'` filter. why: 9 consecutive Linux CI failures were ordinary unit test failures inside edited crates that pass/fail locally in ~15-35 s (2026-12-24).

{WORD_TABLE}
