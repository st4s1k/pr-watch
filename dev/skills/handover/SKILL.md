---
name: handover
description: Save the open topic's hand-over, clear the chat and resume, without settling the topic. Use on /handover, when the chat-size reminder asks for it, or when /settle ends.
allowed-tools: Bash(dev/board-window/target/release/prw-dev settle save *) Bash(prw writing check *)
metadata:
  skill-docs-version: "7"
---

On 2026-11-03, the maintainer asked for `/handover` to be its own command so `/settle` keeps its distinct role. A big chat clears here with its topic still open; `/settle` ends by running this.

Write the topic file and the hand-over in programmer shorthand, since only the dev chat reads them back after a clear (DECISIONS "Text that only sessions read is written in programmer shorthand"). Keep the maintainer's words verbatim in the topic file and hand-over only (never in repo files). Run no writing check on shorthand.

1. The open topic's file `~/.pr-watch-dev/topics/<name>.md` (make the folder and the file if missing): a header (name,
   one line, state, opened), then one `## State` block. Rewrite the whole file at each save, with no dated
   sections (DECISIONS "A handoff is a state file, a task or a message"). The block holds what is
   in flight, what waits and for whom, and the next step. Keep a dropped path and a dated word of the maintainer
   that still limits the next step until the topic closes. Save refuses any open topic's State line over 200
   characters and this block over 6,000: point at a fact that has a place, never copy it. Mark an unchecked
   fact "inferred". Leave out what is done.
2. Pictures: a session's pasted images stay in its own folder, which the session after the clear cannot find. Copy each
   image the topic or the carried message still needs from `images/<N>.png` beside the session's scratchpad folder to
   `~/.pr-watch-dev/topics/images/<topic>-<N>.png` (git ignores it; a message carried again under another topic needs a copy under
   that topic's name), and put that path in `points` (save refuses a carried "[Image #N]" without it).
3. Save:

   ```
   dev/board-window/target/release/prw-dev settle save dev <<'JSON'
   {"topic": "<name>", "done": false, "points": ["~/.pr-watch-dev/topics/<name>.md"],
    "carried": "", "from": "", "lessons": []}
   JSON
   ```

   Points are paths only (`path`, `path:line` or `path#anchor`, from the repo's top), never copied text. The open
   topic's file goes first (save refuses an empty list), then only files this topic needs: the start text lists the
   other open topics. When a message came, `carried` is that message word for word; do not answer it here.
   With no new message, set `from` to the oldest open topic, but a topic that holds up the maintainer's job
   PRs goes first (`dev/memory/job-first.md`), then a high topic ("State: open, high (…)"), and `carried` to its message, so the resume takes it up (the
   maintainer, 2026-11-03). Copy its pictures as `~/.pr-watch-dev/topics/images/<from>-<N>.png`, named for that topic, not this
   one. With no other open topic, leave both empty. A refusal names what to fix: fix it and save again.
   From /settle: `"done": true` and its lessons (save deletes the topic file outright; then point at the DECISIONS
   line and the items, not at it).
4. Last line: "Handed over: <topic>. Clearing." (from /settle: "Closed: <topic>. Clearing."). The Stop hook clears the
   chat and sends resume. The resume goes on with the open topic first (an open topic's hand-over says so), answers the
   carried message, then takes the other open topics in order.
   Before answering it, read `git log --since='<its Opened time>' origin/main`. Work already built makes it ready to
   settle at once.

No decision or item check and no lessons. Those are /settle's job.
