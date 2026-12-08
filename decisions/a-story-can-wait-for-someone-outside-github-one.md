---
name: a-story-can-wait-for-someone-outside-github-one
date: 2026-10-12
section: product
state: in force
---

# A story can wait for someone outside GitHub: one mark per story, amber on the PRs it holds, and Merge holds them.

A mark, *"Waits for Lena: which markets count as void?"* (who, what, a link if any), is kept per
ticket. The ticket is the PR's story, as one dev session per ticket keys it. A PR with no ticket is its own
(`<state_dir>/waits.json`, bin/waits/, bin/waitmark.py). Any session or tool sets it with `pr-watch-ctl.sh wait
<repo> <pr> "<who>" "<what>" [--link <url>]` and clears it with `unwait <repo> <pr>`. On the card, the ⋯ menu's
Waits for someone… opens a small form (the Mac only). The mark's line in the card's Waits part has Clear (the
phone too). Each change is one line in actions.log. While it is set, every PR of the story is amber "Waits for
Lena" with what for and the link's name under it. The opened card's first sentence and the panel's word say it
too. Merge never merges them. It says "held: waits for Lena", before any other wait. Review, Fix and Push go on.
The mark goes when it is cleared, or once no open PR of yours is on its story. While Jira is still asked for a
subtask's story, wait and unwait are refused and the card offers no form. A mark kept under the subtask would hold
that PR alone. PR Watch's messages to sessions name both commands. The page grows 7.5 KB (the component, its form
and its words). `dashboard_bytes` raised to 994083.
Why. The maintainer (2026-10-12), on three PRs of one story green "Nothing open · waits for an approval" with
Merge on, while a question on Slack was open. He said "we are waiting on something to be clarified, but the UI shows
green and ready for approvals, how shall we handle this case to be more visible?", then "queue the mark".
On 2026-10-16 a wait holds the PR it names and every open PR of yours stacked on it. Its base chain reaches the PR,
in that PR's repo. `wait … --story` (the form's "The whole story") holds every PR of the story, as before. The
card's "Waits for Lena" and Merge's "held: waits for Lena" show only on the held PRs; the story's others go on.
Still one mark per story, and a new wait replaces it. A mark kept from before names no PR and stays a story mark. A
stack mark also goes once the PR it names is not open. The form's choice grows the page 1 KB. `dashboard_bytes`
raised to 1070453. Why. A wait on one PR's question held a green, approved PR of the same story that the question
did not touch. `unwait` was the only way out. The maintainer said "yes on the narrower wait".
On 2026-10-22 a mark on you is your move. Its who is "you", your login, your GitHub name or that name's first word
(bin/waits/, the names from the cards). The row, the Merge step and point 4 say "Your go"; point 4 is yours, its
what the move. What you do shows once, folded under the row, opened in the card's sentence "Yours: …". Merge says
"held: your go". The skills pass who "you" and what as the move. That is where, what to do, then what happens. The
page grows 0.6 KB. `dashboard_bytes` raised to 1258434. Why. The maintainer, on a card that showed their own name
three times and never their move, said "what does it wait for … what should I do I DON'T UNDERSTAND".
On 2026-12-01 a hold lists its conditions. Each line of the what after the first that starts with "- " is one:
`<text> | <how to check> | <repo#n>`. The row counts them, "Your go · 1 of 4 met", and the card opens by itself.
Under the mark each condition shows its state, its check as a command to copy or a link, and each PR it names with
that PR's state. A condition with a PR is met once that PR merges, and says so when it closed unmerged. One without
a PR is yours to check: Mark met keeps who marked it and when, and PR Watch never checks it again. A new wait or a
Clear drops those marks. A PR of yours opens its card; any other opens on GitHub. Why. A hold's what was one long
line, cut on the row, with no count of what was left and no state of the PR it waited for. The maintainer picked the
list under the row, and said a hand mark that is never checked again is fine.
