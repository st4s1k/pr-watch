---
name: an-antigravity-session-gets-its-task-only-through
date: 2026-12-17
section: how-we-build
state: in force
---

# An Antigravity session gets its task only through its own hook (2026-12-17).

PR Watch starts an Antigravity session, new or resumed, with one fixed opening line and nothing else. The task is kept
in the session's record. Antigravity's PreInvocation hook asks PR Watch for it (`prw event <id> prompt`), and the
answer carries the task, once. Nothing else of the app is typed into that session before the hook was heard: a message
waits at the one door, as it does at a permission prompt. A session opened with no task gets its first message the same
way, through the hook.

A session with no hook word one minute after its host is up gets the opening line again, at each check. It is not ended
and not started again. The 10 minutes limit of a start stays the last resort.

Why: the guard of a session is one of its hooks. Antigravity can start a turn before its hooks are on, and it reads
them again for each turn (measured 2026-12-17, `dev/specs/agy-compat.md`). With the task behind the hook, a session
whose hooks are off has nothing to work on.
Not taken: hear SessionStart first and then type the task, because that hook comes only with the first message and never
in a resumed conversation. A limit that ends a silent session, because it works without its guard until then.
Cost: one more line in each conversation, and a late start waits one to two minutes.
The dev chat decided this on 2026-12-17.
