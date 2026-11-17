---
name: merged-prs-stay-on-the-page-for-a-day-in-violet
date: 2026-10-07
section: product
state: in force
---

# Merged PRs stay on the page for a day, in violet: × removes the card, Delete remote branch deletes its branch.

A PR the page would show (the watched repos) that merged within `merged_keep` shows in the Merged list at the end of
All. The next rule has that list. Until then it was folded in Quiet. The setting is in Settings › General, "Merged
PRs stay for", a time field, config.json in seconds, default 1 day, 0 none. Yours show in the same list at the end
of My PRs (the rule after next). GitHub's merged purple is on its edge and in the word "Merged". It is `--merged`:
#8250df light, #a371f7 dark, lighter where a dark theme needs it to read. Then it reads "merged 14:41 by <login>".
There is no Review now, no queue, no channel, never a pass or a notification. × takes the card off the page,
kept in the state folder across restarts; nothing on GitHub. Delete remote branch, red, on the title line, only on
the Mac. It is only for a branch of the PR's own repo still there. It is not for one an open PR is on, based on it
or opened from it. There it is greyed, and its hover names the PR, because GitHub would close it. It asks first in
the Shut down dialog's layout, Cancel focused, naming commits pushed after the merge (the button says so too). It
sends one DELETE to the refs API after two reads of the open PRs on it, never tried again once it reached GitHub. If
it was done or deleted elsewhere, the line says "branch deleted". A refusal gives a red line on
the card and one Errors record. The check reads them (`bin/merged/`, a plugin on the check point). It makes one
GitHub search per host for PRs merged since now − merged_keep (a repo GitHub cannot search, the others one by one). A
failure the check's chip already says makes no record of its own. The page grows by about 12 KB (the component, its
gallery states, the setting's help). tests/architecture.json's dashboard_bytes raised.
Why: the maintainer (2026-10-07): "I want to see merged branches in Quiet section, with an expiration period
configurable in settings, default 1d, but also with a delete button", "and in my prs as well, want to see merged
PRs", "not branches", "I see it as violet/purple shade like github", then "I want a separate Delete remote branch
button in the card title, when it's merged, with a confirmation dialog"; × removes the card only ("Remove the
card").
