# Connect a session: pick the Claude session that joins a PR's channel

The maintainer (2026-10-05): "I wish you could connect both sessions in pr watch by selecting the other session
(human redable) list", then "yes, mock it up and queue it". Look: `specs/connect-session-mockup.png` (today, the
picker, after Connect); to be accepted ("lgtm" or changes) before the build.

## Today

A channel's join line is copied by hand (Copy) and pasted into a session, or PR Watch's hook tells a session on the
PR's branch at that session's next prompt. A session on another branch, or one the user wants instead, has no way in
but the paste.

## What changes

- **The list.** The channel box on a My PRs card gets "Connect a session": the Claude Code sessions open on this Mac,
  from `~/.claude/sessions/<pid>.json` (bin/presence.py reads them already), live pid only, never PR Watch's own
  sessions (its review, recheck, channel and conflict sessions by their session ids) or headless ones (`claude -p`,
  entrypoint sdk-cli: the runner's builds). A row: Claude Code's name for the session; the repo (its folder's git
  origin matched to the watched repos, else the folder's name) and branch (read only: `git -C <cwd> rev-parse
  --abbrev-ref HEAD`); busy, or idle and for how long; and, in italics, the first line of its latest request (the
  last user message in its transcript, cut to one line). Order: sessions on this PR's branch in a clone of its repo
  first, marked "on this PR's branch" and picked by default; then the repo's other sessions; then "N more, in other
  repos", folded.
- **Connect <name>.** Records the pick in the channel's record (its session id) and tells that session to join, with
  the alias of its repo (a second session of the same repo gets `<repo>-2`). PR Watch's hook says the join line to
  that session by its id at its next prompt, whatever its branch, once; a picked channel is said to no other session.
  The line under the button says what the session will do (Auto-fix on: fix, test, stage, never push; off: ask
  first).
- **After Connect.** The box: "<name>: busy · told 12:41, joins at its next prompt", then its presence as today once
  it joined; Connect another, Disconnect <name> (a `pr-watch → <alias>: leave` for it, as the skill's leave, so it
  stops), Close. A picked session that ends shows "gone" and the list again.
- **At once, if Claude Code allows it.** First step of the build, with the maintainer watching: does Claude Code's
  session messaging deliver a message to an interactive session (auto mode) at once and without an approval, from a
  session PR Watch can start? If yes, Connect also sends the join line that way ("joins now"); if not, the row says
  "joins at its next prompt" and the spec's next step is noted in DECISIONS. The channel file stays the record either
  way.
- **Or by hand.** The join line and Copy stay under the list.

## Rules

- Only on the Mac page (the list shows what the user typed); never the phone, never the menu-bar panel for now.
- Reading only: PR Watch never types into a session it did not start.
- DECISIONS gets "A channel's other side can be picked from the sessions open on this Mac" with the maintainer's
  words; the tour's channel stop and the docs (My PRs) name Connect; the gallery gets the box's new states.

## Tests

- A fake `~/.claude/sessions` with five sessions (one on the PR's branch, one in the repo on another branch, two in
  other repos, one PR Watch review, one headless): the list shows four, in that order, the branch one picked, the
  review and the headless one left out; a request's first line is cut to one line.
- Connect writes the channel's target; the hook tells only that session (another on the PR's branch hears nothing),
  once; Disconnect appends the leave and frees the target; a target whose pid ended shows gone and the list again.
