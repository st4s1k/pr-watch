---
name: a-ticket-has-a-card-with-or-without-a-pr-watch
date: 2026-10-13
section: product
state: in force
---

# A ticket has a card, with or without a PR Watch session; its question opens the chat, where you answer it (2026-10-13, chat 2026-11-22).

A click on the row opens the card under it. The key, "API-7 ↗", is every row's one link to Jira. A click elsewhere on
a story's row shows or folds its subtasks (Enter or Space too). A subtask's title is no link, as the maintainer approved on 2026-10-13 because the arrow icon was hard to hit. The card says first what happens and whose
move it is. Then come Question, Steps, Repo and Acceptance, read from the session's folder and its `plan.md`
(`bin/tickets/card.py`). Send tells the session your answer through the messenger, as Build it does; the answer then
takes the question's place until the session's next step. Stop ends the session and keeps its branch, worktree and
plan; the row says "You stopped it", with Resume. Open terminal opens its window on the Mac only. A phone's card holds
the row's Build it, which the phone's row has no room for. The page grows by 153 bytes: `dashboard_bytes` raised by
that.
Was: A ticket PR Watch's session holds has a card; you answer its question there, from the Mac or the phone.
Why: specs/mytickets.md (part 2, "The card" and "Asking you, on the page"): "the card's answer box sends your answer
to the session through the messenger … It works from the phone; Open terminal stays for the Mac".
Then (2026-10-16) a story built as itself has a session that works its subtasks one after another and reports under
each subtask's key (`bin/tickets/storywork.py`). Its row says the newest step among them ("ABC-12 · Plan"). With a
question open on any of them, it says "Waits for you · 2" in amber. The card shows each question under its key with
its box, and the answer goes to the story's session. A step never clears a question. Only your answer takes it, or the
session's `pr-watch-ctl.sh unask <KEY> "<why>"` for one answered elsewhere. That is logged as `<KEY> took back its question: <why>`, approved by the maintainer on 2026-10-16. A session had cleared its question with `step <KEY> pr`, as a
step wiped any open question. Claude Code's own question dialog open in its window (AskUserQuestion, read from its
transcript) shows on the card with a button per choice. A click presses the keys that pick it there (Down, Enter). The
row says "Waits for you" in amber. A question of several choices has no buttons. The card's part is not in the page
(`ui/ticketcard/` loads with the tab): `dashboard_bytes` unchanged. Why: on 2026-10-16 a story's row said "Building ·
opening the draft PR" from 18:18 to the next morning while its session waited since 22:42 on a subtask's question. A
restart dropped a question nobody had answered. The maintainer approved showing "Waits for you" in amber, noted the missing input box, and approved putting the terminal dialog on the card. Then (2026-10-19): the card has a part "Jira comments · N"
after Acceptance, closed. It holds the comments your Jira account posted on the story and its subtasks. They are read
from Jira when the card opens, newest first, each with an arrow link to it. It is read only, with no cache
(`bin/tickets/jiracomments.py`, `ui/jiracomments/`). Why: on 2026-10-16 comments drafted by a story's session went up
by hand and nothing on the card showed what was posted where. The maintainer wanted to track comments posted on the ticket.
Then (2026-10-22): everyone's comments on the story and its subtasks, not only those your account posted. Each is
under its author's name (built with "My tickets is calmer…", part 2; specs/ticket-redesign.md). Why: on 2026-10-22, the maintainer picked showing everyone's comments as in the ticket redesign mockup.
Then (2026-10-22) a click on any row but its key opens its card, a ticket's with no session of PR Watch's too. A
story's subtasks are a part of it, "Subtasks · N", never rows under its row. The card says no state sentence (the
row's owner line does, "You: …" or "Nothing for you now: …", `card.SAY`). It has Flow, not "Its PRs", and keeps Open
in Jira until the Jira part goes. See My tickets: one click opens one card. Then (2026-10-23) no Open in Jira. Why: on 2026-10-22, the maintainer found it confusing that clicking the My tickets title opened a panel and subtask list.
Then (2026-11-12) an answer of yours that is a question gets its reply, and the session's question opens again
unchanged. The session runs `prw ask <KEY> --again "<reply>"`. It works only right after an answer, on the question
that answer closed. The question opens through its own table, with no new state. The reply shows above the question on
the card and as a line in the ticket's thread, up to 2000 characters. A round asked again keeps the answers you gave.
The move question uses the same flag. The skill's rule "the answer goes in the new ask" goes (queued item ask-again).
Why: on 2026-11-12 a job session's user answered its ask four times with a question about another ticket. Each reply
cost a new ask of 500 characters that repeated the old question. On 2026-11-12, the maintainer left the earlier questions to our picks.
Then (2026-11-12 12:25) the same answer part also sits on the question's bubble in the Ticket chat. An answer given in
one place shows in both. The chat's bottom box no longer answers a question ("A chat has its own session", its
Then of the same time).
Then (2026-11-17) a ticket's button shows in one place at a time. A folded row shows it in its head. An opened card
shows Resume, Give back or a story's Start at its foot, where Stop sits while a session runs. The head's place then
stays blank. Build it stays in the head. Why: an ended ticket's opened card showed Resume twice, in its head and at its
foot. The foot's copy came from the maintainer's ask of 2026-10-21 to find Resume where
Stop was, with no long move of the mouse. On 2026-11-17 the maintainer picked one at a time from a picture of four ways.
Then (2026-11-22) a card's question has no answer box. Its row opens the chat with the question as plain text, and you answer in words. The chat's session passes the answer to the session that asked. Was: the card's box sent the answer, from the Mac or the phone. Why: on 2026-11-22, the maintainer noted a question is text rather than a widget and should not be overengineered. A work session's question opens the chat like any question.
Then (2026-12-15): a question clears once you reply in its chat, its session moves its step on, or the ticket ends. In a
story's chat a reply answers only the newest open question. A
move of PR Watch's own (stop, wait, resume) keeps it. This replaces "A step never clears a question" of 2026-10-16.
Why: a question was answered in the chat and the step moved to pr, yet "answer its question" stayed for good. The maintainer picked option 2 on 2026-12-15.
Then (2026-12-22, decided by the dev chat): the end of a ticket clears the question that was open then. A question its
session asks after the end is shown and answered like any other.
