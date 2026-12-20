---
name: after-its-pr-merges-pr-watchs-session-on-the
date: 2026-10-13
section: how-we-build
state: in force
---

# After its PR merges, PR Watch's session on the ticket finishes the delivery: the PR's description made true and the QA note in the story's one status comment; PR Watch moves the ticket in Jira.

PR Watch tells the session "merged" as
it tells a finding (`bin/tickets/finish.py`); a session that ended is started again once for it. The pr-implement
skill's "After the merge" does the rest, then `step <KEY> done`; the row says "Closed in Jira · nothing for QA" or
"Ready to Test in Jira". The session keeps one status comment per story (Summary, Pull requests, Differs from the
ticket, Not changed, Waiting on, For QA). It is posted at the first PR and edited in place, never a second. Each
session edits only its PR's row, and the one whose merge is the story's last writes For QA and moves the story. The
guard already lets it comment and move on its ticket's family, nothing else. The next subtask still starts when the PR
opens; it waits for `done` only when it would start at the merge. The session stays open until `done`, for two hours
at most: after that, one record in Errors, and it ends as before. A merge older than a day is left alone. Switch
Finish in Jira (Settings › Automation, `tickets.finish_in_jira`, on by default): off, the session writes nothing to
Jira after the merge and no status comment. Then (2026-10-19): the session moves nothing. The moves are PR Watch's, by
Settings › Tickets › Jira moves (see "Jira moves map each point of a ticket's work to a status"), and the merge is
looked for whatever the switch says.
Was: After its PR merges, PR Watch's session on the ticket finishes the delivery. It makes the PR's description true,
writes the QA note in the story's one status comment, and moves the ticket in Jira.
Then (2026-10-31, `prw`): the QA note is posted by PR Watch, not the session. The session writes the note to a file
and runs `prw jira qa <KEY> <file>`. That is one edit of the story's status comment, under its For QA heading, every
other part kept. There is no edit when the story has no status comment. The two hours are PR Watch's too (`late.rs`).
It logs one error per stay at finishing, then the session ends.
Then (2026-11-12 14:45, story-after-merge): a story has one QA note, and only the session whose merge is the story's
last writes it. PR Watch's message to that session carries every merged subtask of the story, with its key, title and
PR, so the note covers them all. `prw jira qa` refuses a note while another subtask of the story is not merged or
done, and says who writes it and when. A note from before stays until then. A session of an earlier merge edits only
its row. A story whose sessions all said done, with main's run green and For QA still empty, never moves by itself.
Its row asks, in Fully automatic too, with two answers, write the note or "it needs none", which moves it. One block
per subtask under For QA was dropped.
Then (2026-11-16, qa-last-merge): only the maintainer's own subtasks hold the note. A subtask of someone else, like a
DevOps subtask made from a ticket-needed ask, never does. Why: API-8142 on API-8140 has no PR and never merges, so
the note could never be written.
Why: on API-8116 the last subtask's note, for a change with tests only, replaced the whole For QA part. The line about
an earlier subtask's two new columns was gone. The same story had moved to Ready to Test with no note at all. The
maintainer, 2026-11-12 14:38, to one block per subtask: "No, one note"; and on a story with no note: "why does the
story have no QA note?"; 14:45, to the two picks (ask on the row, and only the last session writes): "yes to your
picks".
Why: the maintainer, 2026-10-13, after a test-code-only PR merged and its ticket sat In Progress: "is there anything
for qa? shouldn't the automatic flow decide that?", "ticket workflow handles this type of stuff, shouldn't app's
sibling skill do the same", then "yes" to the session doing it under the guard; and "consistency and congruency is
key, take from ticket workflow the inspiration and make it automated".

Then (2026-12-04): the by-hand checks of a closed subtask are a separate block in the story's For QA part: one
paragraph per subtask, `By hand (<key>): <the plan's By hand text>`. PR Watch's own code writes it, never a session
(`carry_by_hand` in `crates/features/jira/src/byhand.rs`). The story's QA note, written by the session of its last
merge, replaces the rest of For QA and keeps these paragraphs; `prw jira comment --update` keeps them too. Adding the same subtask's line twice adds it once.
Why: the story has one QA note written by one session, and the checks of earlier subtasks must not be lost when it
is written; the maintainer, 2026-12-04: "too much manual intervention".

Then (2026-12-17, topic jira-kept-current-by-itself): the facts of the status comment become PR Watch's own work, see "PR
Watch's own code keeps the facts in a story's status comment true at each check". A session then writes only words there:
Summary, Differs from the ticket, Not changed and For QA. Each part of that item takes its share of this text over when it
is on main. When all your subtasks of your story are finished while a teammate's subtask is open and For QA says something
can be tested, your last finished subtask stands in at Ready to Test; see Then (2026-12-17) in
"Jira moves map each point of a ticket's work to a status, by itself or asked first".

Then (2026-12-20): part 2 of that item is on main. The first post is PR Watch's, at the first ready PR. The session gives
Summary, Differs from the ticket and Not changed, and `ticket-workflow jira comment` puts them into that comment, never a second.

Then (2026-12-20): part 3 of that item is on main. For QA goes with the word that ends the work: `ticket-workflow step <KEY>
done --words <file>` at the story's last merge, refused without it while For QA says "No: not yet". `--words none` says there
is nothing to write. `ticket-workflow jira qa` stays, to change the note later.

Then (2026-12-20): part 4 of that item is on main. A story that ends while PR Watch watches it, with For QA still empty, is a
wait that names who moves next: its session, which PR Watch resumes once and keeps open for the time Finishing has, then
you. Past that time it is one error, and both go once the note is there. A story that had ended before PR Watch's first look resumes
nobody. The question at the Jira move stays.
