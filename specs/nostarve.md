# No PR waits forever behind smaller ones

The maintainer (2026-10-01), on billing #66 ("review: next in the background", 28 min): "this is waiting very long
time". What happened: #66 (516 lines) was queued at 12:33Z; the line is smallest first, and auth #212 (15 lines) and
three private reviews of auth #211 (266 lines, pushed again and again) each went ahead of it; at 13:01Z it still waited.

Build:
- The order the next pass is picked in (bin/background.py, and every place that computes a PR's place): Review now
  first (as today); then any PR that has waited longer than `auto_review.max_wait_minutes` (default 15; 0: smallest
  first only, as before), oldest first; then smallest first. Settings → Reviews: the field with one line of help
  ("A big PR goes first once it has waited this long, so smaller ones cannot keep it waiting"), a time field as the
  others (presets and a number in min or h; an empty setting means its default).
- The card's line says it when it applies: "next in the background · waited 15 min, goes first".
- DECISIONS.md, next to the line's order: the rule, with the maintainer's words.
- Tests: a big PR queued, then small ones arriving every few minutes: the small ones go first until the big one has
  waited 15 min, then it starts at the next free slot; max_wait 0: smallest first always; Review now still first.
