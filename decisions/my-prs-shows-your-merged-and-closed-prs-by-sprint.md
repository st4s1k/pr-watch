---
name: my-prs-shows-your-merged-and-closed-prs-by-sprint
date: 2026-11-17
section: how-we-build
state: in force
---

# My PRs shows your merged and closed PRs by sprint, in a History fold, from GitHub's search and a small link table (2026-11-17).

"History · <count>" is a fold at the bottom of the My PRs card, closed by default, and the tab keeps
it open or closed. It also shows when you have no open PR. Open, it holds the active sprint open at the top, a closed
fold per past sprint, newest first, and "No sprint" closed at the bottom, as My tickets. A sprint and a story are
folds; a ticket with no parent and a subtask are plain rows. Every fold is the shared fold piece with its line under
the chevron, and the column follows its rule: half for a fold holding only folds, else full. A PR is one line:
"merged" in violet or "closed" in grey, the day, a link to GitHub. While History is open, each check runs one search per host for your merged and closed PRs (`is:pr
author:@me is:closed`, after the first full search only those closed since the last one). The search gives title,
state and day. A new table keeps one small line per PR of yours: PR key, its ticket (subtask or ticket), the parent
story if any, and the sprint. A PR the table lacks gets its branch read once, then its line. A ticket's sprint
is its sprint, else its last closed one, from My tickets' Jira read. Full PR rows go after `keep_logs_days` as
before; the link table is never pruned. All your PRs show from the first tick, older ones too. The Merged list
stays, and Clear all does not hide a PR from History. It builds after part 9 of "The page moves to htmx, card by
card".
Why: the maintainer, 2026-11-16 23:49: "I want to see non-open PRs here as well that belong to me". On 2026-11-17
00:28: "can we do all sprints? spoiler closed at the bottom and current sprint at the top just like in tickets?".
At 00:43: "you can get most of the info about a PR from github, by author, but you'll need to store the
relationship to the subtask or ticket, and the parent ticket if any". Then: "delete as usual, but create another
table with stripped down info, I just need to know what PR belonged to what subtask+parent (if there's a parent) and
in what sprint". At about 01:05: "I like C" (a fold, over a checkbox or a button), with "chevrons with lines the
usual 2x2 grid we discussed, for sprint and story". At 01:12: "the rule about half width should apply only to the
spoilers inside spoilers", as scenario-rs's expandable does. Picture: ~/.pr-watch-dev/mockups/my-prs-history/c-folds-4.png, "Yes,
both" at 01:14. The search runs only while History is open: dev chat pick. Topic: `dev/topics/my-prs-history.md`.

Then (2026-12-08): the search gives each PR's branch with its title, so a PR the table lacks gets its line from the search's answer, with no call per PR. Topic history-slow.

Then (2026-12-09): a ticket missing from My tickets' Jira read gets its sprint from one Jira read of 100 tickets per call. The link table keeps it. A PR with no ticket key, or whose ticket never had a sprint, goes in the sprint whose dates hold its merge day. Why: after the branch fix, 101 of 292 PRs still sat in No sprint. The maintainer, 2026-12-09 19:26: "your picks", to both. Topic history-slow.
