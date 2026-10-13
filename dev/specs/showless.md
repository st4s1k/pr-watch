# Show all has Show less

The maintainer (2026-10-01): "having show all needs show less as well in my PRs". A My PRs finding's code box folded
past ~12 lines opens with Show all (dashboard/index.html, `pre.fold`, `codeShown`), and the button then goes away:
the box cannot be folded again.

Build:
- Show all turns into Show less once opened; Show less folds the box again and scrolls so the finding's top stays in
  view (the page must not jump past it). The choice is kept across re-renders as today (`codeShown`, add and
  delete), so a box opened stays open with Show less under it.
- Look for other openers on the pages that cannot be closed again (a "More", "Show all", "+N more") and give each
  its way back, in the same words ("Show less", "Less").
- Tests (test_pages): open, then Show less: the box is folded again (scrollHeight > clientHeight) and the button
  says Show all; opened, then a re-render: still open with Show less.
