---
name: a-prs-notification-opens-its-card-in-the-dashboard
date: 2026-10-03
section: product
state: in force
---

# A PR's notification opens its card in the dashboard, not GitHub.

The click opens the page at the PR's route
(#api/209; #my-prs/api/199 for a call or a merge of yours). It shows its tab, the card scrolled to, its fold opened
and lit for a moment, also through a redraw. The light is flat, a blue edge and a faint blue wash (the picked mockup's
lit card). The queue's rows and the panel's links get the same light. Open on GitHub stays on the card. The desktop
app opens its own window there (--card; the same one again shows without a reload). A plain notifier opens the running
page's address from its run file, and GitHub while no page runs (it stops after 15 min idle). A PR of yours named
as #api/199 goes to My PRs. A merged one lights its Merged line. Any other not listed gets one line on its tab,
"api #209 is no longer open.", with its GitHub link, until you choose another tab. That line waits for cards read
after the click, and for a check that runs. A new PR's card comes with the check that told of it. A notification with
no PR (an error, an update) keeps its own target. The page grows about 3 KB (ui/cardfocus/), so dashboard_bytes is
raised.
Why: the layouts investigation (2026-10-03) showed the click went to GitHub and skipped the app's verdict. On 2026-10-08, the maintainer picked this flow and approved panel 1 of the mockup.
