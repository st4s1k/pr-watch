---
name: handover
description: Save the open topic's hand-over, clear the chat and resume, without settling the topic. Use on /handover, when the chat-size reminder asks for it, or when /settle ends.
allowed-tools: Bash(dev/board-window/target/release/prw-dev settle save *) Bash(prw writing check *)
metadata:
  skill-docs-version: "7"
---

The maintainer (2026-11-03 18:44): "or make it a separate command / hook, that settle uses, cause settle has a certain
responsibility attached to it". A big chat clears here with its topic still open; /settle ends by running this.

Write the topic file and the hand-over in programmer shorthand, since only the dev chat reads them back after a clear (DECISIONS "Text that only sessions read is written in programmer shorthand"). Keep the maintainer's words verbatim. Run no writing check on shorthand.

1. The open topic's file `~/.pr-watch-dev/topics/<name>.md` (make the folder and the file if they are not there): a header (name,
   one line, state, opened), then one `## State` block. Rewrite the whole file at each save, never add a dated
   section under the old ones (DECISIONS "A handoff is a state file, a task or a message"). The block holds what is
   in flight, what waits and for whom, and the next step. Keep a dropped path and a dated word of the maintainer
   that still limits the next step until the topic closes. Point at a fact by its path or commit. Mark a fact you
   did not check as "inferred". Leave out what is done and needs nothing more; git has it.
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
   topic's file goes first (save refuses an empty list), then the waiting topics (`~/.pr-watch-dev/topics/*.md` with "State:
   waiting"), oldest first. When a message came, `carried` is that message word for word; do not answer it here.
   With no new message, set `from` to the oldest waiting topic, but a waiting topic that holds up the maintainer's job
   PRs goes first (`dev/memory/job-first.md`), then a high topic ("State: waiting, high (…)"), and `carried` to its message, so the resume takes it up (the
   maintainer, 2026-11-03). Copy its pictures as `~/.pr-watch-dev/topics/images/<from>-<N>.png`, named for that topic, not this
   one. With no waiting topic, leave both empty. A refusal names what to fix: fix it and save again.
   From /settle: `"done": true` and its lessons (save moves the file to `~/.pr-watch-dev/topics/done/`; then point at the DECISIONS
   line and the items, not at it).
4. Last line: "Handed over: <topic>. Clearing." (from /settle: "Closed: <topic>. Clearing."). The Stop hook clears the
   chat and sends resume. The resume goes on with the open topic first (an open topic's hand-over says so), answers the
   carried message, then takes the waiting topics in order. Set the next one's state to open when it starts.
   Before answering it, read `git log --since='<its Opened time>' origin/main`. Work already built makes it settled at
   once. A waiting topic the maintainer takes up out of turn is set open at once. The topic open before it goes back
   to waiting, so the save's check sees it.

No decision or item check and no lessons. Those are /settle's job.
