# teamcomments

A teammate's open comment on a PR of yours shows on its My PRs card as a finding of its own group, "From reviewers":
"from <login>", its path:line (a link to the thread on GitHub), its comments (the last 3, older folded), "outdated"
when GitHub says so, Copy as prompt and a status menu that marks it here only. Your reply last: "answered, waits for
<login>", muted, not counted, its draft and Post gone. Resolved on GitHub: "resolved" (within 10 min), muted, not
counted, nothing waits on it and nothing more is posted to it. A change request turns the card
amber, "Changes requested by <login>", until that reviewer approves or dismisses. With the PR's Auto-fix on, each new
comment goes to the session on the PR's ticket once one can take it (`bin/teamcarry.py`), named by its label (`c812`:
the id of the comment that opened the thread).

A teammate's comment in the PR's conversation, and a review's own text past a few words, show the same way, each a
finding of its own (`conversation.py`): "in the conversation" or "in a review" where a line comment has path:line, its
link opening it on GitHub, its text whole (past 6 lines it folds). GitHub cannot resolve one: Done or Not relevant
closes it here. A comment of yours in the conversation answers only the comment it names (`named.py`): its link,
its quote (GitHub's "> "), or its author's @login (then their latest comment before yours), in that order; one that
names nothing answers only the latest comment before it, and one that names someone who said nothing answers none.
A quote or a link inside someone else's quote, and an @ in code (`@Transactional`), name nothing.
The one it answers shows "answered, waits for <login>"; the others stay open. Post puts its reply there after the
comment's link and quote ("> [lena](<link>): Rename the flag."), unless the draft links it already, so a second
drafted reply still posts. Left out: your own, a bot's, one hidden on GitHub,
PR Watch's own posts (`core.reviewbody.is_own()`: triage notes, the failing checks' and conflicts' comments, a
rebase's comment, a pass's verdict, review locks), and a review that says only a few words ("check comments",
"LGTM"; an approval up to 8 words: "Looks good to me, thanks!").
A PR with a Post that may have landed is read at each check until a read settles it. Its label is `c` and the comment's or the review's id.

Each comment then takes a finding's settle flow. The session says what it did with one command per comment,
`pr-watch-ctl.sh comment <repo> <pr> <c-id> fixed|"your call"|"not changed" "<why>" [--reply "<text>"] [--folder <path>
| --diff <file>|-]` (`bin/commentreport.py`), shown under the comment as a finding's line: "fixed, staged" (green;
"fixed, pushed 4a1b2c3" once the push Auto-push asked for carried it, "· replied" once its reply is up), "your call"
(amber: the card needs your call, `bin/needsyou.py`), "not changed", each with why. An approving review's note your
session said "not changed" is settled by that word (`settled.noted()`): muted, not counted, Merge does not wait on it,
its drafted reply keeps Post; GitHub cannot resolve it and no reply goes under it. A fix names where it is, as a
finding's reply does (`bin/fixplace.py`): its folder, its diff, or with neither the folder the command runs in, refused
at once when that cannot hold the fix. It goes to the review as "fixed locally" with that place, so the review reads
that local work again; Auto-push waits for every open comment as for every finding (`bin/pushready.py`). The reply the
session drafted (`--reply` is optional) shows under the comment with Post (for a fix, once it is pushed) until a reply
of yours is in the thread on GitHub: one click posts it there in your name, once. Each post reads the thread on GitHub
again first (`fresh.py`): the check's read may be minutes old, and nothing goes when a reply of yours came after the
comments your session's word saw, or a teammate's comment did (it waits for a new word). The messages ask your session,
after the push, to reply, resolve the threads that are fixed and keep open, with a reply saying why, the ones it
disagrees with or that wait on something. With Auto-push on, your session posts a fix's reply itself after that push, by
the same path (`bin/postreplies.py`). With **Post every reply** on (Settings › Automation, `post_every_reply.on`, on by
default) a "not changed" reply goes up that way too, after the push or at once when no push is due; that comment then
holds Merge until the teammate it answers reads your reply: they reply, resolve the thread, or approve the PR after
it (the card's `unread`: "waits for <login> to read your reply", `readback.py`). An approving review's note holds
nothing. Off, a "not changed" reply goes up only on your Post. A post that may have landed (a timeout) is not posted
again until the next read shows it is not there. A teammate's comment the session had not seen
when it spoke makes the word (and a post) no longer hold: the comment is open and waits for a new word. The review is
asked to read a fix once per head it is at (`bin/teamcarry.py` ask_review()), so a word said while it was behind goes
once it reaches the PR's head. A PR told its comments before the session had this command is told its open ones once
more (told.py's WORDS). pr-watch never resolves a thread; your session follows its own rules.

## What it takes

- From core: `core.files` (written whole, one writer at a time; `keep_only` drops what the read no longer has),
  `core.clock` (stamps), `core.github` (`failure_kind`; `transient` and `NEVER_SENT`: whether a failed post may have
  landed), `core.log` (`one_line`), `core.reviewbody` (a pr-review lock or the old guard's hold is no change
  request; PR Watch's own posts are no teammate's comment).
- From the host: `check` (after each check of the watcher: the read, what is gone dropped, a timed-out post settled),
  `routes` (the status menu, Post), `github.gh` (one GraphQL read per PR that moved; before each post, one GraphQL read
  of its thread, then Post's one GraphQL write), `config` (Post's repo and its host), `clock`, `log` (a post in
  actions.log), `report` / `recovered` (the Errors panel).
- From the check's files: `<state_dir>/dashboard-cards.json` (`bin/cardread.py`): each repo's `mine` with its
  `updatedAt`, so a quiet PR costs no read. `me` and `host` of each repo from the config.

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `check` and `routes` |
| `card(state_dir, repo, number, found=None, marked=None, words=None)` | the card's part: `{"threads", "changesRequested"}` or None; each thread with its `label` (`c812`), its `mark`, your session's word while it holds (`said`), `replied` (your reply is its last on GitHub), `answered` (also once resolved, or its reply posted) and `unread` (the login Merge waits for to read your "not changed" reply) (cards.py) |
| `take(state_dir, repo, number, ready)` | the comments to tell your session now, marked told: each one once; none while `ready()` says nobody can take them (told.py) |
| `waiting(state_dir, repo, number)` | `{label: when}` of the comments told to your session that wait for its word: what its `ack` takes, and the card's owner line under each (told.py) |
| `pending(state_dir, repo, number)` | the labels of the comments `take()` would tell now, nothing marked: a comment that waits for a session, which Auto-fix starts one for (`bin/takeover.py`; told.py) |
| `retell(state_dir, repo, number, labels)` | the comments of these threads are told again, to the session Auto-fix started in place of yours (told.py) |
| `MARK`, `MARKS` | the status menu's address, `POST /api/teamcomments/mark` `{"repo", "pr", "id", "mark"}`, and its words |
| `POST` | Post's address, `POST /api/teamcomments/post` `{"repo", "pr", "id"}`: the draft posted once (post.py) |
| `found`, `marked`, `words` | the read, your marks and your session's words, read once for every card |
| `label`, `place`, `named` | a thread's short name (`c812`), its place (`src/db.py:42`, `in the conversation`), the thread a label names |
| `where_is` | its place after a name: `at src/db.py:42`, `in the conversation`, `in a review` |
| `labels` | a PR's labels as the commands list them (`c812, c901 (resolved)`): the comment and reply commands |
| `unresolved` | GitHub has the thread open |
| `STATES`, `FIXED`, `CALL`, `UNCHANGED`, `say(state_dir, key, thread id, state, why, reply, at, head)` | your session's words; its word kept, with the PR's head (said.py) |
| `flow(state_dir, repo, number, head, since)` | `{"calls", "waiting", "fixed", "unread"}`: what Auto-push waits for (settled.py) |
| `calls(state_dir, repo, number)` | the comments left to you, as `bin/needsyou.py` lists a call |
| `fixes`, `pushed` | each comment fixed in a few words for the message to your session; the ones the push carried |
| `replies`, `reply` | the fixes' drafts to post after that push (and the "not changed" ones: `unchanged`); Post's path for one (`bin/postreplies.py`) |
| `every_reply(config)` | Post every reply: `post_every_reply.on`, on by default (readback.py) |
| `unanswered(host, state_dir, config, key, threads)` | of those threads, the ones GitHub still has open with no reply of yours, each read again now (`bin/pushseen.py`: its message names only these) (fresh.py) |
| `unasked`, `asked`, `newest` | the fixes the review was not asked to read at its head, and that ask kept; a thread's newest teammate's comment (what a word has seen) |
| `FOLDER` | its folder in the state folder |

## The files it owns

- `<state_dir>/team-comments/read.json` (and its `.lock`): the check's read, written whole (a thread read again just
  before a post replaces its own, and the check's write keeps it for a PR it did not read now): `{"<repo>#<n>":
  {updatedAt, readAt, shape, changesRequested, approvals (each teammate's latest approval), threads: [{id, path,
  line, outdated, url, by, answered, resolved, comments: [{id, by, at, text, url, mine}]}]}}`, then the comments on
  no line (`kind`: `conversation` or `review`, no path, never resolved, `answered` by a comment of yours after it,
  which follows it in `comments`). Only threads whose first comment is not yours, resolved ones too; a PR of yours
  no longer open goes.
- `<state_dir>/team-comments/marks.json` (and its `.lock`): `{"<repo>#<n>": {thread id: mark}}`, written by the
  dashboard; a thread or PR no longer read loses its marks at the next check.
- `<state_dir>/team-comments/told.json` (and its `.lock`): `{"<repo>#<n>": {"ids": [comment ids told], "words": 2}}`.
- `<state_dir>/team-comments/said.json` (and its `.lock`): `{"<repo>#<n>": {thread id: {state, why, reply, at, head,
  seen, asked, posted, unsure, waits, pushed}}}`: your session's word on each comment (on the PR's head, having seen the
  teammates' comments up to the id `seen`), its drafted reply, the head the review was asked to read the fix at, when
  your Post or your session sent it (`unsure`: it timed out, settled by the next read) and the push that carried its
  fix; a thread no longer read loses it at the next check.

## How it reads GitHub

After each check, for each PR of yours whose `updatedAt` moved since its last read (or never read, or its record has
another `shape` or none: one read before v1.161.1 lacks the comments on no line, so each PR is read once after the
update), and every 10 min for one with a thread not resolved or a change request (GitHub's `updatedAt` does not
count a resolve; it counts a new comment or review, so a comment on no line left open is no reason to read again):
one GraphQL read of its last 100 reviews with their text, its last 100 comments in the conversation, and its review
threads (100 per page, 10 pages at most), each thread's first 50 comments. A
reviewer asks for changes while their last approval, change request or dismissal is a change request; a pr-review
lock or the old guard's hold says nothing. A repo the check did not read well keeps its PRs as last read; a read that
fails keeps the PR's last read and is tried again at the next check, one record in the Errors panel unless the
check's own chip says it.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, `register` |
| `read.py` | the read and its file |
| `conversation.py` | a comment in the conversation and a review's own text, each as a thread |
| `named.py` | which comment your reply in the conversation answers: the one it names; Post's reply names its comment |
| `authors.py` | who wrote a comment (you, a bot), and one comment in the read's shape |
| `marks.py` | the status menu's marks |
| `said.py` | your session's word on each comment and its drafted reply |
| `settled.py` | where each comment stands: settled, your call, waiting, its fix read |
| `post.py` | Post: the drafted reply on GitHub, once |
| `readback.py` | Post every reply: a "not changed" reply posted holds Merge until its author reads it |
| `fresh.py` | a thread read again on GitHub just before a post: a reply of yours there already, or a teammate's comment after your session's word, means nothing goes |
| `told.py` | what your session was told |
| `cards.py` | what the card shows |
| `routes.py` | the status menu's and Post's addresses |
