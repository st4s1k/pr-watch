# pr-watch tells the Claude session on your PR's branch each new finding

The maintainer (2026-10-05): "I wish you could connect both sessions in pr watch by selecting the other session
(human redable) list", then "yes, mock it up and queue it"; later the same day: "we gotta signal a dev session from
another session that a channel needs listening to", "without mods, cause mods are only local to my machine, and
another user that installs pr-watch might not have them, or not want them", "if it can be done with code it's even
better, with hardcoded prompts with variables like channel name and so on", "I want to select the session from
the pr card in PR watch, and then let it do it's thing, notify the dev session of new findings", then "actually I don't
see a point for a picker for a session, we know the PRs branch, just find the session with the same branch, and only
show the picker if there are multiple, sorting on top/first the one with the most recent discussion".
Look, accepted ("lgtm, accepted"): `specs/connect-session-accepted.png` (today, the picker, after Connect).

## Why

- Seen on billing #62 (2026-10-05): the channel closed at 14:32 (all fixed), reopened by itself at 14:53 with a new
  finding, the review joined at once; the dev session heard nothing until 19:19 (its watch ended with the close; the
  hook speaks only at a prompt).
- A session "listens" through a Monitor, and Claude Code ends every Monitor after 30 min at most (the tool's own
  limit); only a turn of that session starts it again. Telling a session to "join" only starts another 30-minute
  watch. So nobody listens: pr-watch carries each message and wakes the session it is for.

## Auto-fix is the switch

The maintainer (2026-10-06): "will there be a new toggle?", then "just making sure Auto-fix coveres the messaging
part, if it's off no messaging, if it's on, fixing found issues automatically". No new switch: Auto-fix (`auto_fix.on`,
off by default, on the My PRs title) decides.
- **Off:** pr-watch tells your sessions nothing by itself: no message, and no hook line about the findings or the
  channel at your next prompt. The card keeps the findings with Copy as prompt and Send (a press is yours: Send then
  sends to the session on the branch, found the same way).
- **On:** pr-watch tells the session on the PR's branch (below) the open findings and each new review's result, and
  the message says what Auto-fix asks: fix each, run the repo's tests, stage the change (git add), say so, never
  commit or push (DECISIONS "Auto-fix").
- A flip is a settings.log line as today; the box says which: "Auto-fix off: nothing is sent by itself" / "Telling
  <name>: fixes, tests, stages".
- "Stop telling <name>" stays, per PR, with Auto-fix on.
- DECISIONS "Auto-fix, next to Auto-rebase on the My PRs title": its off/on lines change to these.

## Which session: found, not picked

- **Found by itself.** pr-watch looks in `~/.claude/sessions/<pid>.json` (bin/presence.py reads them already) for the
  Claude Code sessions with a live pid whose folder is a clone of the PR's repo (its git origin) on the PR's head
  branch (read only: `git -C <cwd> rev-parse --abbrev-ref HEAD`), never pr-watch's own (its review, recheck, channel
  and conflict sessions by their session ids) or headless ones (entrypoint sdk-cli: the runner's builds). It looks
  again before each send, so a session that opens on the branch later, or one that left it, is seen.
- **One:** it is told, with no press. The channel box says "Telling <name> (idle) · told 12:41 (f1, f2)".
- **Several:** the one with the most recent discussion is told (the latest message in its transcript,
  `~/.claude/projects/<folder>/<sessionId>.jsonl` modified last; else the session file's `updatedAt`), and the box
  shows a picker of only those sessions, that one first and picked: a row is Claude Code's name for the session,
  busy or idle and for how long, and in italics the first line of its latest request. Picking another switches to it
  (kept for that PR until it ends or leaves the branch).
- **None:** nothing is sent; the box says "No Claude session on <branch>: the next one you open there is told at its
  first prompt", and the hook does that as today.
- **Stop:** "Stop telling <name>" on the box stops the sends for that PR (and says so to the session); "Tell
  <name> again" undoes it.
- **The look:** the accepted picture (`specs/connect-session-accepted.png`) still sets the box's style and the rows;
  its list now shows only when several sessions are on the branch, only those. The maintainer's words settle the
  change: no new mockup.
- **Or by hand.** The join line and Copy stay under the box.

## What pr-watch tells, and how (code, fixed templates)

- **To the session found (or picked):** when it is first found, the open findings; then each new private review's result (new, fixed,
  still open, by id), a mark you set on the card, and each message the review writes to it. Code builds the text
  from a fixed template, e.g.
  `pr-watch, {repo} #{pr} ({branch}), private review at {head}: {n} new, {k} fixed, {m} still open.\n\n{findings in
  the words of Copy as prompt}\n\nAnswer in {file} as the open-channel skill says (no watch needed: pr-watch brings
  the next message).`
  One short `claude -p` run sends it with a fixed prompt: "Send exactly this message with SendMessage to {session}
  [{ref}], then print SENT, or HELD and the delivery notice." Only SendMessage and ListAgents allowed; run from the
  state folder, never a repo; a short time limit. No Claude session of pr-watch stays open for this. One actions.log
  line per send.
- **Tested 2026-10-05:** a SendMessage from the pr-watch session (auto mode) to the ticket-board session (an
  interactive session, mode "prompting") arrived at once as a cross-session message, with no approval asked. A
  mod has `$.session.send()` (no Claude turn), but pr-watch uses no mod: `claude -p` with SendMessage stays.
- **Held for approval** (Claude Code holds a message when the two sides run in different permission modes): the box
  says "waiting for your approval in ORD-022", one info record in Errors (Claude Code's rule, not a failure), and the
  next message still goes. Lost without a word: the box says "not delivered" after 2 min with nothing back from the
  session, and Copy stays.
- **To the review:** each message your session writes in the channel file to the review (or to all) is typed into
  the review's window by pr-watch (bin/paneinput.py: one paste, Enter, seen sent), or its session is reopened with its
  memory and it is typed there. The review needs no watch either.
- **No join, no watch:** the join line and the open-channel skill say "do not watch: pr-watch brings each message"
  for a channel pr-watch carries (the registry row says so). Channels close and reopen as today (pr-watch reopens one
  with new findings); the session found stays the one told across a close and a reopen.
- **Not the message socket directly** (`messagingSocketPath` in the session's file, `peerProtocol` 1): Claude Code's
  internal protocol, not documented, may change with any update. Look again if it gets documented: then no `claude -p`
  run is needed at all.
- A Claude Code without session messaging (no `peerProtocol` in its session file): the hook tells that session at
  its next prompt, as today, and the box says so.

## Rules

- Only on the Mac page (the list shows what the user typed); never the phone, never the menu-bar panel for now.
- pr-watch never types into a session it did not start; it only sends it messages through Claude Code.
- No Claude Code mod: only what every install has.
- No new switch and no Connect press: Auto-fix is the switch; a session on the PR's branch is the one working on it;
  "Stop telling" is the way out, per PR.

## Tests

Plain functions; a fake `~/.claude/sessions` and transcripts; a fake `claude` on PATH that records the `-p` call and
its flags; a fake pane for the review:
- sessions on the PR's branch, in the repo on another branch, in other repos, a pr-watch review, a headless one: only
  the branch ones count; one is told with no press; none: nothing sent and the box's words;
- two on the branch: the one with the newest transcript is told and listed first; picking the other switches the
  sends to it; one that leaves the branch is dropped at the next send;
- the first find sends the open findings once; a new review's result is sent; "Stop telling" stops the sends and
  "Tell again" resumes;
- HELD gives the box's words and one info record; the next message still goes; no answer in 2 min: "not delivered";
- a message from your session to the review is typed into the review's window; one from the review is not typed back;
- a Claude Code without messaging: no `claude -p` call, the hook's way;
- Auto-fix off: no `claude -p` call and no hook line for the findings, Send still sends; on: the message asks to fix,
  test and stage, never commit or push; a flip changes the next send.

## DECISIONS

- "pr-watch tells the Claude session on the PR's branch each new finding; a picker only when several are there, the
  most recent discussion first", with the maintainer's words above.
- "pr-watch carries channel messages; no session listens", with the 30-min Monitor limit as the why.
- "pr-watch never depends on a Claude Code mod", with the words above.
- Change: "The review 'listens' only while its watch of the channel's file runs" for carried channels.
- The tour's channel stop and the docs (My PRs) say who is told; the gallery gets the box's new states.

## Next, not in this item

"Channels leave pr-watch" (`specs/channels-leave.md`): only after the maintainer has used this and says it works.

## A first build was stopped

The maintainer, while it ran: "should be the same thing with a few filters and conditions". Its partial work (6 min,
bin/channel.py, channelhint.py, channelwords.py, presence.py, dashboard/server.py) is in the stash of
../pr-watch-work/dev: `git stash list` shows "Connect build stopped 2026-10-06 00:10 (picker version)". (A second build, stopped at 00:18
when Auto-fix became the switch, had only brought a skill edit in: commit db74c01, kept.) Look at it first
(`git stash show -p stash@{0}`) and reuse what fits; leave the stash in place.
