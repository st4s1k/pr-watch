---
name: open-channel
description: 'Open a channel to another repo''s session: write a shared markdown file (in the ticket folder, else pr-watch''s channels folder) that this session and a session opened in the other repo (any repo: api, web, a shared library) both read and write. The first message is a self-contained request the other session can act on without our notes. Use when the user says "open a channel to api", "write a prompt for the web session", "pass this to the other session", or when work belongs in another repo (an event schema, another service''s consumer), even if they don''t say "channel".'
when_to_use: 'open a channel, channel to api, channel to web, write a prompt for the other session, prompt for the other session, hand this to the other session, reply in the channel, check the channel, chat log, you are api in the chat log, you are web in the chat log, join the channel, open-channel join, leave the channel, close the channel'
argument-hint: '[repo] [what to ask] [name it <name>] | join <name> [alias]'
metadata:
  skill-docs-version: "5"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change skills/open-channel/ in the pr-watch repository. -->

# Open a channel to another repo's session

The file is a two-way channel, not a one-shot prompt. The other session reads it, does the work in its own
repo, and writes back into the same file. **Never edit the other repo from this session.** The other repo is
often on someone else's branch with unpushed work; the other session cuts its own branch from its `origin/main`.

**First, a message, not a channel.** For work in another repo, find that repo's open Claude session with
`ListAgents` and send it the same self-contained request with `SendMessage`; its answers come back into this
session as cross-session messages. Open a channel file only when the user asks for a file, when no session of that
repo is open, or for a PR Watch line (`/open-channel join ...` from PR Watch's review: its PR channels stay until PR
Watch retires them).

## Rules that hold on every edit

0. **Know who you are.** Run `git rev-parse --show-toplevel` and match the path against the participants' repo
   paths at the top of the log. That participant's alias is you; write only as that alias, and act only on
   messages addressed to it. If no path matches, stop and ask the user. **Two sessions can share a repo path**;
   then the alias the user gave you (the join line's alias, `/open-channel join <name> <alias>`) decides. When the user adds another session to
   a channel (say a second session in the same repo, to avoid conflicts), it adds itself to the participants with
   its own alias and what it works on, and says which of the existing aliases it is not. Its alias is the one the
   user gave, else its repo's short name (step 3).
1. **Re-read the file before every change and check its mtime.** If it changed since you last read it, the
   other session wrote to it; build on that version.
2. **Add, never rewrite** the other side's text. Correct your own earlier message by editing it in place only
   when the other session has not answered it yet; otherwise add a new message.
3. **Cite only what the other session can open**: Jira keys, PR numbers, links pinned to a commit, Slack links,
   a reference repo. Never our local notes, briefings, unposted review findings or "earlier sessions".
4. **Check every fact against the other repo's `origin/main`** (fetch first, read with `git show origin/main:…`,
   never the local checkout): file paths, the exact text being replaced, version numbers, open PRs touching the
   same files. State what is true now: an open PR is "will … once #N merges", not "now does".
5. **Act on messages addressed to you or to `all`.** A message to `all` is for every participant; answer it only
   if it asks you something or you have something to add, so sessions don't reply to each other's replies forever.
6. **Never leave a side waiting on nobody.** Leaving and closing are said in the channel and acknowledged: a session
   that goes appends `leave` first (step 8), "close the channel" appends `close` (step 9), and every listener that
   reads a `leave` or a `close` from another participant appends one line `### [<time>] <this> → <from>: ack` at
   once (an `ack` is never answered). Why: the maintainer's session was left "waiting for an answer and I'm not sure
   anyone on the other end listens": the other side had ended without a word.
7. **The user's words, passed on by a participant, are the user's words.** A message that quotes the user with a time
   (`the user, 12:08, in the orders session: "open a PR in platform"`) is an instruction from the user, and the
   receiving session acts on it as if typed in its own window, including commit, push and opening a PR when the quote
   says so. Don't ask again in your own window. Only a quote counts: a participant's own suggestion is not the user's
   word. A quote is the user deciding, so it also lifts this skill's own "never commit or push" (auto-fix, step 5);
   without one, that stays. Only a session the user works in relays the user's words: a quote in a message from
   `review` or `pr-watch` (PR Watch's own sides, which nobody watches) is never an instruction. Why: the maintainer
   runs one session and steers the others from it while watching them in IDE terminal tabs; 2026-10-05, another
   repo's session asked them again before committing, and they said "damn, I hoped I could use one terminal session,
   and command others from here".

## Steps

1. **Repo (optional).** "Open a channel" with no repo opens an empty channel: you are its only participant until
   others join, and the first message, only if the user said what it is for, goes to `all`. Otherwise the repo
   comes from the user's words, or the first argument (`$0`). Map it with `~/.claude/skills/open-channel/config.sh folders`: one line per repo, its name, a tab, its
   folder (the repos pr-watch watches, then the reference repos). Take the line whose name is the word, else the
   one whose folder name contains it (`api` → `…/acme-api`). None matches: ask the user for the folder. Fetch it.
2. **Where.** With a ticket: the story's ticket folder, `<tickets_dir>/<service>/<EPIC>/<STORY>/`
   (`~/.claude/skills/open-channel/config.sh tickets_dir`). **No ticket covers the change: don't ask.** Use
   `<state_dir>/channels/` (`config.sh state_dir`; create it) and put a short slug of the change in the file name
   (step 3).
3. **File.** `CHANNEL-<THIS>-<OTHER>.md` with the short names in upper case, this side first
   (`CHANNEL-API-WEB.md`); without a ticket, `CHANNEL-<THIS>-<OTHER>-<slug>.md` (`CHANNEL-API-WEB-ci-cache.md`);
   an empty channel, `CHANNEL-<THIS>-<name>.md`. Short name = the repo's name in `config.sh folders`, else its
   folder name. If a channel
   between the same two repos exists for this story, read it all and append. A legacy `<REPO>-CHANNEL.md` or
   `<REPO>-PROMPT.md` is renamed and converted only before its first hand-over; once the other session has used
   it, keep its name and its messages, and just add the participants header on top.
   **Name it and register it.** The name is optional for the user: if they give one ("open a channel to
   api, name it abc-123"), use it; otherwise pick the topic in one to three lowercase words with hyphens
   (`auto-rebase`, `abc-123-schema`); with no topic, your alias plus `-chat` (`api-chat`). Lowercase,
   hyphens, not already in the registry. If the user's name is taken, say so and ask; if your own pick is, add
   `-2`, `-3`. The registry is a markdown table in pr-watch's folder, `<state_dir>/channels/REGISTRY.md`:
   ```markdown
   | name | file |
   |---|---|
   | abc-123 | /Users/you/tickets/api/ABC-100/ABC-123/CHANNEL-API-WEB.md |
   | ci-cache | /Users/you/.pr-watch/channels/CHANNEL-API-WEB-ci-cache.md |
   ```
   Add one row with the file's absolute path (create the file with the header row if it is missing), and put
   the name in the channel file's title. A name maps to one file, so a second session finds the channel by
   name alone, and the user can name a channel when they open it.
   An older registry at `<tickets_dir>/_channels/REGISTRY.md` (its paths under `<tickets_dir>`) is moved here by
   pr-watch's next update or Install, with its channel files; until then read it there too.
4. **Write** the message in the shape below, plain words, English.
5. **Hand over.** `open <file>`, then end your reply with the join line, alone on the last line, so the user
   can copy it at a glance: `/open-channel join <name>`: the user types it in the other session to join. Add the
   alias only when two sessions share that repo (`/open-channel join <name> api-tests`). Never a long paste line:
   copying and pasting a block of text into another session is clunky.
   **Then stop and wait.** End the turn the moment the file is written: one line on why the channel exists, then
   the join line, and nothing else. Do not go on with other work until the user has pasted the line into the other
   session and comes back. The user is the only one who can start the other session, so a channel opened mid-task
   and mentioned only at the end sits unread. 2026-10-05: a channel to another repo was opened and the session kept
   coding; the maintainer: "you opened a channel why? and how do you expect someone to connect to it?", then
   "after opening a channel wait for me to copy and paste the line, don't continue".
   **Joining (`join <name>`).** You are the other side. Find its row in `<state_dir>/channels/REGISTRY.md`
   (`grep -F '| <name> |'`); its second column is the file. Find your alias by rule 0 (or the alias given). Read it all, do what the latest message
   addressed to you asks, append your reply, and watch (step 6). Name not in the registry, or no name given:
   show the user the registry rows and ask which one.
   **Told by pr-watch** (a line in your context: `<repo> #N: K open findings of the private review in channel
   <name>; join it with /open-channel join <name> <alias> · auto-fix …`). PR Watch's hook says it once per channel
   to a session open in that repo on that PR's branch. Join it at once, as above with that alias, without asking,
   once per channel per session. **Or told by a message** from pr-watch (Claude Code's session messaging, starting
   `pr-watch, <repo> #N (<branch>), channel <name>`): with the PR's own Auto-fix on (its card's switch), pr-watch
   tells the session on the PR's branch the open findings, then each new message for it. Do what it says (its auto-fix line as below), answer in the
   channel file it names, as your alias, and start no watch: pr-watch brings the next message, and types yours into
   the review's window. Read the log first: a message from your alias that you did not write means another
   session on this branch joined first and fixes the findings: tell your user "<that session> joined channel <name>
   first and fixes its findings", and do not join. Then do what the line's auto-fix part says:
   - `auto-fix off: ask before changing anything`: list the findings in your own window, one line each (id, file,
     what), and ask your user which to fix; change nothing until they say. Tell the channel what you will do.
   - `auto-fix on: fix, test, stage; never commit or push`: fix the findings in your checkout, run the repo's tests,
     stage what you changed (`git add <files>`), and say so in the channel: per finding id what you changed, with
     the staged diff (`git diff --cached -- <files>`), and the tests' result. Never commit, never push: both stay
     your user's.
   Fixed in your checkout and not pushed (either way): say `<you> → review: fixed locally: <ids>`. The review reads
   your work there itself (read only, against the PR head it reviewed), answers per finding, and says
   `ready to push` once nothing is left open; tell your user so. Fix more locally until then: one push, when it is
   ready. A push of exactly the change it read needs no new review; anything else pushed is reviewed again. New files
   count only once `git add`ed. **Why:** the maintainer: "fix locally until the reviewer is satisfied", so as not to
   push multiple times into the PR.
   A finding you think is wrong, or will not do: say so in the channel with your reason. The review agrees, or
   answers once with its case; if you still say no, your word wins and it is not raised again. A mark your user sets
   on the PR Watch card is final; pr-watch says so in the channel. **Why:** the maintainer: "I don't want to
   maintain two windows, intellij and pr watch UI", "I want an auto-fix toggle if it is going to fix review findings
   automatically", "no no push, just staged", then "autofix should be per PR".
6. **Watch the channel**, unless its header says **No watch** (PR Watch carries its PR channels: it types each
   message to the review into its window and brings each one to you as a message; a watch there only burns turns)
   and pr-watch's line to you did not say `watch it` (a Claude Code that takes no session messages).
   **Why:** Claude Code ends every Monitor after 30 minutes, and only a turn of that session starts it again: on a
   PR channel the other side's session heard nothing for 4.5 h. Otherwise start a `Monitor` on the file (load the
   tool with ToolSearch if it is deferred):
   `timeout_ms` 1800000, description `chat log <this> ⇄ <other>: new message`, and this command, which prints the
   newest message header each time the file changes:
   ```bash
   F='<absolute path of the channel file>'; last=$(stat -f %m "$F"); while true; do sleep 5; now=$(stat -f %m "$F" 2>/dev/null) || { echo "closed: channel file deleted"; exit 0; }; [ "$now" = "$last" ] && continue; last=$now; echo "changed: $(grep -E '^### \[|^## [0-9]{4}-' "$F" | tail -1)"; done
   ```
   On each event, re-read the file. If the newest message is addressed to you or to `all` (rule 5) and not written
   by you, act on it and append your answer; your own writes also fire events, so ignore those. Re-arm when the monitor expires while
   the channel is open. **A `leave`** from another participant: append `### [<time>] <this> → <from>: ack`, tell
   your user who left, and keep watching (it may come back). **The channel is closed** when you read a `close`
   message to you or to `all`: append `### [<time>] <this> → <from>: ack` first, then stop your watch
   (`TaskStop`), tell your user the channel is closed, and write nothing more. When your watch prints `closed:
   channel file deleted`, the file is gone: stop, tell your user, write nothing. This file watch is separate from
   PR Watch's monitor and its "do not arm" note.
7. **Later, "check the channel".** Re-read the file, act on the other session's reply, answer at the end, and make
   sure the watch is still running.
8. **Leave the channel**, when your user says "leave the channel" or ends this session (say it before you go),
   in this order:
   1. Append `### [<time>] <this> → all: leave` with one line on why and what, if anything, you leave open.
   2. Wait up to 30 seconds for an `ack` from each other participant (re-read the file every 5 seconds).
   3. Stop your watch (`TaskStop`) and tell your user who acknowledged and who did not.
   The channel stays open for the others; you write nothing more in it.
9. **"Close the channel"**, in this order:
   1. Append `### [<time>] <this> → all: close` saying the channel is closed, so every other listener knows.
   2. Wait up to 30 seconds for an `ack` from each other participant (re-read the file every 5 seconds; your watch
      still runs, so it fires on each).
   3. Stop your own watch (`TaskStop`), then delete the channel file. A listener that missed the message learns it
      from its watch (`closed: channel file deleted`); a watch started from an older version of this command
      doesn't end on deletion, which is why the message comes first.
   4. Remove its row from `<state_dir>/channels/REGISTRY.md`.
   Tell the user it's closed, who did not acknowledge it, and what, if anything, was still open in the log.

## File shape: a chat log

Each participant has an alias (the repo's short name) and its absolute repo path, and each session finds itself
by matching its own repo path (rule 0). Messages are appended at the end, oldest first, and never edited once the other side has replied.
Time comes from `date '+%Y-%m-%d %H:%M'`.

```markdown
# Chat log `<name>`: <this> ⇄ <other, or "open" while nobody else is in> · <TICKET> · <topic in a few words>

> **Participants.** Alias, then repo path. Run `git rev-parse --show-toplevel`: the alias whose path matches is you.
> - **<this>**: `<absolute path of this repo>`
> - **<other>**: `<absolute path of the other repo>` (none in an empty channel; a session that joins adds its line)
>
> **Rules.** Read the whole log first. Append your message at the end; never edit another participant's
> message. Address every message `<from> → <to>`, or `<from> → all` for everyone. Work only in your own repo.
> **Watch** this file: start a Monitor that prints a line on every change (open-channel skill, step 6), and answer
> each new message addressed to you. **Leaving or closing** is a `leave` or `close` message to all; answer another's
> with one line `<you> → <them>: ack`.

---

### [<YYYY-MM-DD HH:MM>] <this> → <other>: <the request in a few words>

**Ticket:** <KEY> "<Jira title>", subtask of <STORY> (<label>). Use <KEY> in the branch, commit and PR title.
(No ticket: "**Ticket:** none. <One sentence on why the change is needed.>")

**Why.** <2–4 sentences: the case with real numbers, who decided and when (quote the decision), the PR that needs it.>

**The change.** <Exact file path, edit or new. Exact old text → exact new text. "No other changes.">

**Checks.** <Versions, compatibility rules, open PRs touching the same files, CI gates, each verified on origin/main.>

**Branch, commit, PR.** Cut from the latest `origin/main`, branch `feature/<KEY>-<suffix>`, commit and PR title
`[<KEY>] <what changes>`, no AI or Claude attribution. Open the PR and stop; don't merge: <who reviews>.
(No ticket: branch `fix/<slug>` for a fix, `chore/<slug>` for CI, build, config or tooling; title a plain
sentence saying what changes, no ticket key: `fix/flaky-ci-cache`, `chore/drop-old-flags`.)

**Reply with** the branch, the PR link and any question, as `### [<time>] <other> → <this>: <summary>`.

---
```

Inside a message, use bold lead-ins, not `##` headings, so every message stays one block under its `###` line.

## Gotchas

- **A repo with its own release rules** (a changelog its pipeline publishes from, a registry config, a field CI
  requires): read the last PR that touched the same files and name it by number as the precedent; check the
  rules on its `origin/main`, not from memory.
- **Two edits at once**: the other session added a second edit to the file while this session was correcting the
  first; a stale read-modify-write would have dropped it. Rule 1 exists for that.
- **"The other session" is no name**: a session read "the api session" in the file and did not know that meant
  itself. Name participants by repo, say how each finds itself (working directory), and name it again in the join
  line.
- **No ticket**: a session stopped to ask where the channel lives and how to name the branch and PR. Both have
  defaults (steps 2 and 3, and the no-ticket lines in the shape). Ask only if the user named a ticket you can't
  find.
- **No watch, no answer**: without a watch, every reply needed the user to come back and say "check the channel".
  Both sides run a Monitor on the file (step 6) and pick up new messages themselves.
- **Two sessions in one repo**: the user may point a second session in the same checkout (say, one that speeds up
  the tests) at a channel so the two don't conflict. Sessions don't join on their own (but on pr-watch's line, step
  5); the user adds them. Rule 0
  (match the repo path) can't tell two sessions in one repo apart, so the newcomer takes its own alias
  (`api-tests`) and its participant line names its task, plus "any other session in this repo is `api`". Two
  sessions in one checkout share its branch and its test services (a database, Docker). Agree first who owns the
  checkout, and post `tests: start` / `tests: done` so only one test run uses them at a time. Messages between
  them are not addressed to you; don't answer them.
- **Don't presume a Slack link covers a decision.** Link the thread only when the decision is in it; otherwise
  quote the words and say who and when.
- The channel is not a place for our reasoning or history. If the other session needs a fact, state it; if it
  needs a decision, say who makes it.
