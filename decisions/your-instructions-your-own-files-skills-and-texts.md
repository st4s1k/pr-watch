---
name: your-instructions-your-own-files-skills-and-texts
date: 2026-10-09
section: product
state: in force
---

# Your instructions: your own files, skills and texts come on top of pr-implement; the guard stays above them.

Settings › Tickets, at its top, has a plain list (no pills). It shows where (Every repo or one repo), kind (File,
Skill, Text), the value, Edit and ×. Then come Add a file, Add a skill, Add text, and the guard's line. Kept in
`<state_dir>/instructions/list.json`, each text as its own `<name>.md` beside it, never in config.json. Each change
acts at once, as Phone's switch does, so it is never a change for Save; it is a settings.log line. At each start of PR
Watch's session on a ticket, `bin/tickets/extraprompt.py` writes every repo's, then the repo's own, to
`instructions.md` in the ticket's folder. A file and a text are read fresh; a skill is loaded at the start and wins
over pr-implement (see below). The first prompt names that file and never carries the text. A file, skill or text that
is gone stops the start, and the row says which ("Could not start: your rules file is gone: ~/Notes/coding-rules.md",
with Start). The guard's limits stay above them all. On the phone the list only shows. Its changes answer on the Mac
only, as the setup does. A path is the Mac's, and a text is what PR Watch's own session follows. The page grows about
12 KB (`dashboard_bytes` raised), because Settings draws every section into one form, and its search reads them all.
Built in two parts; "Start in my session" is the second. Start in my session: a skill picked in Settings › Tickets'
last row (`<state_dir>/instructions/mine.json`, at once, a settings.log line). It gives each row of My tickets a ⋯
menu, on the Mac only, with the look of a card's ⋯. Its item opens your own Claude session on the ticket, "Use the
<skill> skill: let's work on <KEY>", named "<KEY> · <skill>". It opens in your local folder of the repo PR Watch
picks. It runs in a window on PR Watch's tmux server that counts as yours (`pr-watch+mine-<KEY>`, no review's, none
Auto-fix started; `bin/ticketmine.py`). It has your settings and permissions, with no guard, no permission mode, no
model of PR Watch's. You drive it. The terminal opens on the page, and the menu's Open terminal opens it again while
its window runs, whatever the session calls itself by then. PR Watch writes nothing in your checkout. Your session
does, as one you open yourself. A claim comes first (by "Start in my session"), then a second look at PR Watch's
sessions, so its own never starts there. The claim stays after your session ends, as every claim, until you let it go
(`unclaim-ticket`). A ticket you began stays yours. One the press made goes again when the session does not open or
ends within 1.5 s; the row then says how. Not while a session is on the ticket, yours or PR Watch's. Its row in
Settings has the look of the two numbers above it, not the mockup's one line. One look per section. The page grows
about 4 KB (`dashboard_bytes` raised). The row is drawn with Settings. The ⋯ menu loads with the tab.
Why: on 2026-10-09, the maintainer asked for the flow to accept custom skills, prompts, or local rule files. They left room to refine the design (the first My tickets spec, part 4). The order is the rules model's. Most specific wins. The file: the first prompt goes on tmux's command line, which refuses a long one.
Then (2026-10-12) a skill taken as rules only added checks; replaced 2026-10-15 after the maintainer ruled that custom skills must take priority over defaults. Yours win. Where a file, a
text or a skill of Your instructions differs from pr-implement, yours wins. That covers the branch's name, commits,
the PR's title and description, scope, the order of the work, and what to check. Only PR Watch's limits stand above
them. They are the guard's (its folder, its own branch, no merge, Jira written by PR Watch only). A step the guard
refuses is left out, not tried. As an exception, the maintainer noted that waiting rules meant for direct terminal work give way when auto switches in the app are turned on. A skill can say to ask or wait for the
user's word. If a switch of PR Watch's is on for that step (Build by itself, Merge, a Jira move set to by itself), the
switch wins. With it off, the session asks on the ticket's row. The skills are in the session's context from its first
message, so none depends on being remembered. At each start `bin/tickets/skillload.py` writes `skills.md` in the
ticket's folder. It holds pr-implement, each skill Your instructions name for the repo and the code and test skills
those point to (writing-std, code-style-rules, verify-changes). The launch gives it to Claude Code's
`--append-system-prompt-file`. Not a hook (Claude Code keeps only 10,000 characters of a hook's output), and not a mod
(the rule "pr-watch never depends on a Claude Code mod"). Cost: with ticket-workflow named, `skills.md` is about 145
KB, some 36k tokens in the session's context on every turn. The maintainer's call to reduce (a smaller skill, or fewer
pointed-to). Reviews and Auto-fix already open with their skill named in the first prompt. They are unchanged. Why: a
session read instructions.md but never loaded ticket-workflow, and named its branch as the repo's mix does. Its PR's
description took pr-implement's shape over ticket-workflow's rules. The maintainer asked why the skills were not read beforehand. Earlier cause: ticket-workflow, taken for every repo, clashed with pr-implement three times. Its
"never commit or push" stops the draft PR, its "the ticket wins over the architecture" drops the question, and its
Jira moves meet the guard. The guard and the switch rule now settle those.
Then (2026-10-16) a decision record that differs from the ticket is no longer asked. The ticket wins, and the session
flags it in plan.md and the PR and goes on, as ticket-workflow says ("PR Watch's sessions settle by rule what a rule
answers").
Then (2026-12-02) composition, not inheritance. Settings › Claude Code lists the flow's steps in plain words. They are plan and build, private
review, fix, review of others' PRs, conflict and check. Each shows PR Watch's own default, clearly marked.
Per step one main piece, PR Watch's default or one of yours that replaces it.
Under it any number of your own appends, each a skill, a file or a text. The prw- skills
are the app's inner work. No screen names them and no skill of yours has to load one. PR Watch puts its own and
yours together at each start. Push, PR, merge and Jira stay the guard's, with no append or replace. Each row says
when its pieces load and whether they were found. On 2026-12-02, the maintainer explained that `prw-` skills are internal app work and preferred composition over inheritance so users never have to remember app-specific skills.
A skill holds no infrastructure. PR Watch adds its step's start and end to the session at the start, apart from any skill. They are what the step must leave behind, the claim and the push. So a skill that replaces a step changes its rules only, and the state machine stays PR Watch's. A good replacing skill is its writer's job. On 2026-12-02, the maintainer added that devs handle skill quality. PR Watch injects infrastructure details at session start so the state machine stays separate.
