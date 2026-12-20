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
Why: on 2026-10-13, a ticket session found the wrong repo and asked, and trying to restart it on storage failed. The session cannot leave its worktree, Resume keeps the repo, and Start picks the same one. It moves only on a yes or a repo name. A question in reply gets answered in chat before asking again. After a move, the chat shows it moved rather than claiming no session runs.
Why: on 2026-10-29, on the quiz, the maintainer chose answering then asking again. Earlier a session mistook a rhetorical question about ops for approval and moved with it unanswered.
Then (2026-11-25) the session moves to the repo its ticket, story, or parent PRs name, asking only when unclear. Was: it asked "Move to <repo>?" whenever the ticket pointed elsewhere. Why: a ticket session asked about a repo named on a "Repo / Service:" line. On 2026-11-25, the maintainer dismissed that question and asked to prompt only when the repo cannot be inferred.
Then (2026-12-19, a build added it from queue item "A ticket moved to another repo goes on with what its session already knows") the session goes on with its whole conversation: it is resumed by its id from the new folder, found under whichever project Claude keeps it, and its first words name the ticket. A move whose session cannot start puts the ticket back in its old repo, so the same answer or word can be given again.
