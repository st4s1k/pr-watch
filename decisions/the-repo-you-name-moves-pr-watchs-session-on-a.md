---
name: the-repo-you-name-moves-pr-watchs-session-on-a
date: 2026-10-13
section: product
state: in force
---

# The repo you name moves PR Watch's session on a ticket there.

The session asks when the ticket points to another
repo. It acts only on your yes to its ask or the name of a watched repo. A question gets an answer and the same ask
again (the maintainer, 2026-10-29). Then it runs `pr-watch-ctl.sh repo <KEY> <repo>` and stops
(`bin/tickets/repomove.py`). PR Watch ends that session and removes its worktree when it holds no commit or change of
its own. It starts a new session in `<repo>-<STORY>` at origin's main, its first prompt a Resume that says why it
moved and to read `$WORK/notes.md` first. The ticket's folder stays; its plan, question and answer go, and so does a
Build it said for that plan. The start's repo and why change ("you named web"). A repo not watched, the same repo, or
a ticket whose PR is open is refused, with why. A start of the move that fails keeps the old session running, and
Start takes it up there again.
Why: the maintainer, 2026-10-13: a ticket's session found the wrong repo and asked, and the answer "restart it on
trading" led nowhere. The session cannot leave its worktree, Resume keeps the repo, and Start picks the same one. It
moves only on a yes or a repo name. A question in reply gets its answer in the chat, then the session asks again; on a
move the chat says "Moved to <repo>", not "No session runs".
Why: the maintainer, 2026-10-29, quiz "Answer, ask again", after a session took "why would you start it in ops then?"
as a yes and moved, the question unanswered.
