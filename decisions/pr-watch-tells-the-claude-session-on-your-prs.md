---
name: pr-watch-tells-the-claude-session-on-your-prs
date: 2026-10-05
section: product
state: in force
---

# pr-watch tells the Claude session on your PR's branch each new finding; a picker only when several are there, the most recent discussion first.

(Which session: one per ticket since 2026-10-07, the rule below; no picker.)
It finds the session itself in Claude Code's own list (bin/devsession/devsession.py). It looks for one that
runs now in a clone of the PR's repo (its git origin) on the PR's head branch. It never takes one pr-watch started
(its reviews, its messenger, the runner's builds). One: with the PR's own Auto-fix on, it is
told with no press. It gets the open findings first. Then it gets each new review's result, a mark you set on the
card, and each message the review writes to it. One line on its card says "Telling API-12 (busy) · told 12:41 · Stop
telling". Several: the one whose log was written last is told. The line lists only those, it first, to pick
another (kept for that PR while it is on the branch). None: nothing is sent and the hook tells the next one at its
first prompt. There is no telling line, but a note next to the PR's Auto-fix, in place of what starts the next review:
"The finding waits for a session on <branch>; the first one you open there gets it." ("The 2 findings wait"). The note
then lists the sessions in the repo's clones on other branches, each with its branch ("Other sessions in api: API-7 on
main"). A Claude Code without session messaging gets the hook's way, as before. "Stop telling" per PR, the last row of
the session's name menu, is said to it. "Tell again" there sends the open findings once more (also after a message
held or not delivered). After a stop nothing about the PR goes to that session, by itself or by a press, also with
Auto-fix off. That holds until you pick it again (Tell again, or picked back in the name's menu). A Send press then
asks which session, as approved by the maintainer on 2026-10-08 when a Send and the review's answer bypassed a stop. Each
message is built from fixed templates (bin/devtell.py). It is sent by one short `claude -p` run whose list is
SendMessage and ListAgents, in the state folder, within 2 min. A message Claude Code holds for an approval is said on
the box with one info in Errors, and the next one still goes. One its session's log did not take in 2 min is "not
delivered". Only on the Mac.
Why: the maintainer wanted code to signal dev sessions via templated prompts. They asked to match the session on the PR's branch automatically instead of showing a picker unless multiple exist. Multiple choices sort by most recent activity. Seen on a PR (2026-10-05): its channel reopened with a new finding and the review joined at once. But
the dev session heard nothing for 4.5 h. A message between two sessions was tested on 2026-10-05 and delivered at
once, no approval.
The note: on a card, the line read "No Claude session on <branch>: the next one you open there is told at its first prompt" beside sessions busy in other branches. On 2026-10-06, the maintainer asked why nothing happened even with auto-fix toggled on. They approved adding the note next to the switch.

Then (2026-12-22): the words "not delivered" and "at its first prompt" went with the messenger. PR Watch sends a message
it could not type again at the next check, and the action log has the reason. "Tell again" stays for a session you
stopped. With no session on the PR, its open items wait for one. PR Watch starts one by itself or offers "Start a fix
session".
