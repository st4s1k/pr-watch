---
name: each-kind-of-session-has-its-own-model-and-effort
date: 2026-10-13
section: product
state: in force
---

# Each kind of session has its own model and effort; the CLI's own by default, for every kind.

Settings ›
Reviews › Model per review has a row per kind. The kinds are full review of others' PRs, their recheck, your first
private review, your private recheck, description-only, conflict, and answering your session (key `channel`). Each row
has a model and an effort. The models are Default, Opus, Fable, Sonnet and Haiku (Claude Code's /model list, in its
order). The efforts are Claude Code's default and Low to Max. They are stored as `auto_review.models.<kind>`
(bin/reviews/models.py, the one table that Settings' rows and rules come from). Save keeps each kind's value, as every
field keeps its default once saved. A config saved before keeps what it holds. The old single `auto_review.model` and
`effort`, no longer shown, are every kind's default until then. One that is none of their choices is dropped on Save,
never refused (nothing in Settings could fix it). The kind is decided as the session starts. Someone else's PR is a
recheck once a pass of this Mac read it to its end. A recheck self-start that turns into a full review keeps the
recheck's model. A reopened session keeps its pass's kind, and one reopened to answer your session is that kind. The
kind, the model and the effort go into the record and sessions.log, for the card, the Sessions sheet and Activity.
Activity's Models this week (bin/activity/modelweek.py) works per kind and model. It counts passes, new findings a
pass, missed ones, and units a pass with their share. New findings count private passes only, because a review of
others' PRs posts on GitHub and PR Watch does not count them. Missed (bin/passfound.py) is a new finding on a file the
PR did not change since the head the code pass before reviewed. It is charged to that pass. It is unknown when git
cannot tell, and a description-only pass is never charged. A session resumed later, by Open terminal or your session's
message, adds its use to its pass's line. Units weigh tokens as the plan does, so the shares compare, and Settings ›
Usage shows them in % of the plan (the entry "PR Watch reads your plan's usage only after you turn the read on"). The
failing-check pass has its row in the table (`checks`). PR Watch's own session on a ticket has two rows, `planning`
("Planning a ticket", the session starts on it) and `building` ("Building a ticket"). At Build it, when the building
row names another model or effort than the session runs on, its window starts again in the same conversation. It uses
`claude --resume <id>`, the building flags and the same guard, with Build it as its first message. Rows that match
send only the word. A config saved with the older `implementing` row reads as both rows holding its choice; a row of
its own wins; Save writes the two.
Why: the maintainer, worried about usage: "I am worried about using Sonnet 5.5 does it use less tokens? what are the
risks?", then "yes and I want it configurable in settings". Claude Code's own by default (2026-10-13, which ended Opus
by default and the Sonnet trial of the private recheck): "we settled on that for ME, doesn't mean it should be for
everyone". A plan whose Claude Code runs Sonnet would spend its limit on Opus. Planning and building apart
(2026-10-15, after the dev runners' plan/build split): "I wanna try this plan and implement thing on PR Watch as well,
where we choose models in settings". The answer to two rows and a restart at Build it in the same conversation was
"yes".
Then (2026-11-04): Build it always ends the plan session. It starts a build session of its own name
(`<ticket>-<repo>-build`) that resumes the plan's conversation, the building flags or not. Was: a restart only when
the building row differs, else the word sent to the running plan session under its plan name. Why: the maintainer:
"why not call things what they are?" (the rule "In the automatic flow each PR gets a fix session of its own").
The model list is Claude Code's /model list (2026-10-15, the maintainer, showing /model beside Settings: "why are not
these models used in dropdowns ... as in /model command", then "queue both"). It is Default (recommended), Opus,
Fable, Sonnet, Haiku, so a row can name any model Claude Code offers.
Then (2026-12-04): the models and efforts a row offers come from the CLI that runs PR Watch's sessions (the entry "PR
Watch knows only the tools it runs on"). On Claude Code they are its /model list, as before. On Antigravity they are
agy's list (Gemini 4 Neon, Carbon, Hydrogen, and Claude on agy), and Default is agy's own model. Was: Each kind of
session has its own model and effort; Claude Code's own by default, for every kind. Why: on 2026-12-04 the maintainer
picked Antigravity's CLI as a second CLI for PR Watch's sessions, to try the Gemini subscription's new models.
Then (2026-12-03): the kinds Chat and Fix have their rows in Settings too. A chat keeps its own model and effort,
picked in its message box. The Settings row is only the default for a new chat. A pick restarts that chat's session
in the same conversation, after the reply it works on. Why: the maintainer: "Fix and Chat have no model setting at
all yet. chat should have a model and effort picker", and their pick "In the chat box" for [session-models-6].
