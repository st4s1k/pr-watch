---
name: pr-watchs-session-only-skills-load-only-in-its
date: 2026-11-01
section: how-we-build
state: in force
---

# PR Watch's session-only skills load only in its sessions (2026-11-01).

pr-check, pr-conflict, pr-fix and
pr-implement are no longer linked into `~/.claude/skills`; their descriptions (3,564 characters) stop loading in the
maintainer's own sessions. They load in the sessions PR Watch starts in tmux. The builder picks the mechanism after
checking it works there: a plugin folder passed to those sessions, or typed-only skills the first prompt invokes. An
earlier link is removed once. Amends "The installed skills are your copy..." (a Then line there points here).
Built (2026-11-06): a plugin folder, `<state>/session-skills/` (`.claude-plugin/plugin.json` and `skills/<name>`,
links to the copies), passed with `--plugin-dir` to the fix, conflict, check, plan and build sessions. A session
invokes the skill by its plain name, as before. Checked with a real `claude -p --plugin-dir` run that loaded a skill
only the folder held.
Why: the maintainer, quiz 2026-11-01 about 18:05, pick 1: "all 4". The skills are only for sessions PR Watch starts,
and every description in every request costs tokens and wrong skill picks.
Then (2026-11-11): the four are named `prw-pr-check`, `prw-pr-conflict`, `prw-pr-fix` and `prw-pr-implement`, so a
session invokes `prw:prw-pr-fix` and so on. An earlier link at the plain name moves with the copy.
Then (2026-11-16 15:23): the installer removes a link in `~/.claude/skills` to a session-only skill, at install and at
each update's skills step. It also removes the four old `pr-*` links in the plugin folder. A link or a folder of the
user's own stays. A session whose skill does not load says so. Why: since 2026-11-11 02:51 nine fix, conflict, check,
plan and build sessions ran without their skill. Claude Code skips a plugin skill when a user skill links the same
folder, and the step that removed the link was deleted on 2026-11-11. The dev chat removed the five links by hand at
15:23. The maintainer, 2026-11-16: "Queue as VIP (Recommended)" on [fix-skill-denied-2].
