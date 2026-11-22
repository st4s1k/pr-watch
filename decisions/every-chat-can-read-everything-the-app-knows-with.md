---
name: every-chat-can-read-everything-the-app-knows-with
date: 2026-10-26
section: how-we-build
state: in force
---

# Every chat can read everything the app knows, with PR Watch's own read words. Its own tools are free too (2026-10-26; every read in every chat, 2026-10-29; free tools 2026-11-12).

This Claude Code has no Grep or Glob
tool. So the New ticket chat got the words of `bin/chatreads/` in its spec's `ctl_words`. That chat is the only chat
with its own session that `bin/chatstart.py` launches, besides future ones. The words are `code <repo> <pattern>` and
`code <repo> show <path>` (git at origin's main of a watched repo, fetched first, never the work tree). They also
include `board open` and `board "<words>"` (the team's open tickets, or a search by words). The rest are `prs
all|<repo>`, `pr-checks <repo> <number>`, and `refs` (the reference repos). Each only reads; the guard allows only the
words a spec names. The Ticket chat borrows the ticket's session, which already runs every word; its message only
names these. A rule is `<word> *`, so a word with no argument is not allowed. The session says `board open`, `prs
all`. Why: chat d8967421, 2026-10-26: the New ticket session could not check Jira for a duplicate or find the PR
behind a failing check. The maintainer said "you're the boss".
Then (2026-10-27) the Ticket chat has its own session and its own word list. The list is made from one table per spec
with the guard's words and its first message. A word may run bare only where its table says so. ("A chat has its own
session; it reads its card's sessions and messages them only through PR Watch", 2026-10-27).
Then (2026-10-29) the reads are one list that every chat has. Only a chat's changes stay its own (New ticket its
draft, the Ticket chat its messages to its ticket's sessions). The list is everything the page shows, by one word over
the page's own read addresses. Those are cards, tickets, sessions and their history, Activity, Errors, Logs, Usage,
Settings without passwords or tokens. So a new screen is readable by every chat at once. The list also holds what the
page does not keep, read from GitHub and Jira. That is a PR's description, changes and comments (open or merged), one
ticket's whole text, main's history of a file. Why: the New ticket chat of API-5121 could not read #172's changes and
said "I could not read the #172 diff here, only its title"; the maintainer, 2026-10-29: "there is a presumption that
an AI chat in an app knows everything about the app, or at least can check everything", then "yes".
Was: each chat's spec named its own reads (New ticket: `code`, `board`, `prs`, `pr-checks`, `refs`).
Then (2026-10-31, `prw`): the list is `prw read list` (each address with what it holds). It also has `prw read
<address>` over the page's GET addresses with passwords and tokens cut (a POST address is refused). Then `prw read pr
<repo> <n>` (the checks failing on it too), `ticket <KEY>`, `board [open|<words>]`, `prs [all|<repo>]`. It has `log
<repo> [<path>]`, `code <repo> <pattern>` and `code <repo> show <path>`, with `refs`. Each argument is checked as a
name, a number or a path inside the repo, and a bad one exits 2. The bare-word bug cannot come back, because a kind's
table is the guard and the first prompt.
Then (2026-11-12 12:25) a chat's session may also read with its own tools, as your settings allow. PR Watch's read
words stay as the way to read what the app knows. Was: never Grep or Glob or free Bash. Why: a chat's session is your
own Claude session now ("A chat has its own session", its Then of the same time).
Then (2026-11-18) one read form writes: `prw read job <repo> <job-id> <file>` saves a CI job's log into the session's own scratchpad and prints its line count, so a review need not redirect. The guard refuses any other file. Every other `read` form only reads. Why: a review could not save a job log, and a redirect rule would be a broader rule ("A background session's allowed list stays tight").
Then (2026-11-22) a chat reads more. `prw read card <KEY|repo#n>` gives a card's whole context fresh, and the first message of a chat on that card holds the same text. `prw read session <id> [--last n]` gives any session's history, live or ended. The read addresses gain what the page's addresses hold and the list lacked, such as `my-prs`, `map` and the other chats' threads. A test holds the list against the GET routes of `prw serve`. Why: the maintainer, 2026-11-22 02:29, "chat can access birds eye view information about everything that happens in the app and dig in anywhere if necessary" and "if some are missing for chat info retrieval need to be added".
