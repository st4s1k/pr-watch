# Comments only still locks while it reviews

The maintainer (2026-10-02), on auth #213 (author in the "dotnet" group, rule: Comments only), no progress on GitHub
while its pass ran: "I don't see the process, the progress, when I set the rule to only comment, when does the
progress message shown?", then: "no it still should lock because it is in the process of review, I don't want it
merged until I finish". This changes the decision "Settings resolve per repo and author": Comments only was "comments
and a closing comment; never a lock, an approval or a change request".

Build:
- A Comments-only pass takes the same short "reviewing" lock as a full review (start-pass), with its status and
  progress ("Step 4 of 6", the actions table), and end-pass always takes it off ("Lock off: this review no longer
  holds the merge."), also when a step fails (as today for full reviews).
- What stays forbidden for Comments only: an approval, and a change request as the verdict (end-pass refuses both,
  as today); its findings are comments, then the closing comment / triage note.
- Not reviewed: no pass, no lock (unchanged).
- The settings help for the level (Settings → Repos & rules, the docs' Repos & rules page, the tour's words if they
  say "never a lock") says: "Comments only: the review holds the merge while it runs (its lock), then leaves only
  comments: never an approval or a change request."
- DECISIONS.md: change that decision's Comments only part, with the maintainer's words.
- Tests (fake gh): a Comments-only start-pass posts the lock; the status loop refreshes it; end-pass dismisses it
  and posts no approval and no change request; a failing step still takes the lock off; Not reviewed posts nothing.
