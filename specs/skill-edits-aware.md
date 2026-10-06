# PR Watch knows the skill edits it took in; only a real clash is discussed, with the session that made it

The maintainer (2026-10-06), after four "kept both versions" warnings (jira-ticket, simple-message: the installed
copies had people's names and ticket keys, the release had the same rules made neutral, so the three-way merge saw
both sides change the same lines at every update, and the active copies also missed the repo's later fixes):
"I think PR watch should not be mentioned in the skills themselves, but when the skills are changed PR watch should
be aware of those changes, and if any conflicts arise with the new changes and the pr-watch app, open a discussion
with the session, and if necessary wait for my input on this matter". Shown:

- What you'll see: no "kept both versions" for an edit PR Watch already took into the repo. A real clash (a release
  changed the same lines differently, or the edit breaks something the app runs) opens a channel to the session that
  made the edit; what they can't settle, or a closed session, waits for you in Waiting for the maintainer, with one
  notification.
- What happens by itself: before each build PR Watch takes every skill edit into the repo, neutral (as now), and
  remembers which; at the next update that file takes the release's copy quietly, yours kept in skill-edits.
- What stays: skills never mention PR Watch; your edit stays active until settled; nothing is deleted.

the maintainer: "yes queue it".

Keeps DECISIONS "The installed skills are your copy: edits stay, and an update merges them with the new release"
(bin/skillsync.py: `<state_dir>/skills/<name>`, the merge base in `skills-base/`, `<file>.new` on a clash) and widens it.

## 1. Taken in: a record shipped with the release

- A new script (e.g. `bin/skilltaken.py record <state_dir> [<skill>...]`) writes, for each installed skill file
  that differs from the repo's, the sha256 of the installed file into `skills/.taken.json`
  (`{"<skill>/<file>": ["<sha256>", ...]}`), keeping older entries (a file may be taken in several times). Hashes
  only: no text of the installed copy leaves the Mac in the repo.
- The runner's step 0 (tools: `~/Workspace/pr-watch-tools/runner-prompt.md`, not in this repo) calls it after it
  brought an edit in, in the same "Skills: edits from other sessions" commit. The build of this item only adds the
  script and its tests; the pr-watch session changes step 0 when the item ships (it is told so in its memory).
- `skills/.taken.json` is not a skill file: skillsync never installs it into `<state_dir>/skills/`.

## 2. At an update: a taken-in edit takes the release's copy quietly

- skillsync's merge, per file, before the three-way merge: when the installed file's sha256 is listed for that file
  in the new release's `skills/.taken.json`, the release already holds that edit. Copy the installed file to
  `<state_dir>/skill-edits/<YYYYMMDD-HHMMSS>-taken/<skill>/<file>`, install the release's, update `skills-base/`, and
  no Errors line (one actions.log line).
- Else as today: unchanged by you → the release's; changed by you only → yours; both, merged cleanly → merged; both on
  the same lines → yours active, `<file>.new`, and step 3.
- On a colleague's Mac the hashes never match theirs: their updates behave exactly as today, step 3 included.

## 3. A real clash: a channel to the session that made the edit

- A clash: a `<file>.new` left by the merge (both changed the same lines and the edit is not taken in), or a skill
  file the app runs (a script the app's code calls, e.g. jira-ticket's scripts, pr-review's) whose edit makes the
  app's own call of it fail its parse check (`python3 -c ast.parse`, `bash -n`).
- Find the session that made the edit: Claude Code's transcripts (`~/.claude/projects/*/*.jsonl`), the latest
  Edit/Write/MultiEdit whose file_path resolves into that skill folder (`~/.claude/skills/<name>/…` or
  `<state_dir>/skills/<name>/…`, links resolved); bin/devsession.py finds and messages sessions already.
- Live: open a channel to it, as the app's other channels (the open-channel registry in the state folder): the
  first message is self-contained: which skill and file, what the release changed there and what the edit changed
  (both sides' lines), the question "which should stay, or how should they be combined?", and "change only the skill
  file in <state_dir>/skills/<name>; write it neutral (no people's names, ticket keys, service names); end with
  SETTLED or ASK-MAINTAINER <why>". On SETTLED with the `.new` gone or merged: the Errors line is resolved by itself.
- Closed (no live session), no answer in 30 min, or ASK-MAINTAINER: one notification ("Skill <name>: an edit
  clashes with the update: needs you") and the Errors line says what waits and where (the channel file, the two
  versions). Yours stays active meanwhile.
- One channel per (skill file, release); never a second for the same clash.

## 4. Never

- No skill text mentions PR Watch for this (the maintainer: "PR watch should not be mentioned in the skills").
- Nothing is deleted: replaced copies go to `skill-edits/`; `skill-edits/` folders are not put back by themselves.

## Docs and tests

- DECISIONS "The installed skills are your copy ...": the taken-in record, the quiet replace, the channel on a clash,
  the maintainer's words above. CHANGELOG **Changed**. TOUR: nothing visible changes beyond Errors and a channel.
- Tests (written, not run: the tests job runs them): record writes the installed file's hash and keeps older ones;
  a taken-in file is replaced quietly, its copy in skill-edits, no Errors line; a not-taken-in clash leaves `.new` as
  today and starts one channel to the session found in a fake transcript; no live session → the notification and the
  Errors line; the same clash never opens a second channel; `.taken.json` is never installed as a skill file.
