# My PRs: the findings panel reads cleanly

The maintainer, on a My PRs card with 4 findings (billing#61, 2026-10-01): "this doesn't look good". Seen in the
screenshot:
1. Rows overlap: each finding's code box (with its horizontal scrollbar) runs into the next finding's first line
   ("L222 doubleGift…" and "L90 PRICING…" are half hidden under the box above).
2. The file path headings (bold monospace, full repo path) run past the card's right edge into the side column.
3. Code boxes cut long lines and show a thick scrollbar.
4. The session line wraps badly and repeats what Open terminal gives: "review done · open for questions until 11:13
   (tmux pr-watch-billing-61) · Open terminal · Close".
5. The band heading "MY PRS 8 · A PRIVATE REVIEW: NO COMMENT, LOCK OR STATUS ON GITHUB" is a long all-caps line.
6. The tab badge said "My PRs 3" over a band of 2 PRs. The maintainer: "it shows 3 while there are only 2 as far as
   I can see". It counted open findings (2 + 1); every other tab's badge counts PRs.

Fix:
- Each finding is a block in normal flow: its text, then its code box, then the next finding with a gap; nothing is
  absolutely positioned or given a fixed height; the actions (Copy as prompt, the state select) sit at the top
  right of their finding and never overlap the text (they wrap under it at narrow widths).
- File headings: the file name in the body font (semi-bold), the directory before it smaller and muted, wrapping
  anywhere (overflow-wrap: anywhere), never wider than the card; the full path on hover and in Copy as prompt.
- Code boxes: lines wrap (white-space: pre-wrap, overflow-wrap: anywhere) so nothing is cut and there is no
  scrollbar; a box taller than ~12 lines is folded with "Show all".
- The session line as on the other cards: "review done · open for questions until 11:13 · Open terminal · Close"
  (no tmux name; it moves to Open terminal's hover).
- The band heading: "My PRs 8" like the other bands, with a short muted line under it in normal case: "Private:
  nothing is posted on GitHub."
- The tab badge counts PRs, as the other tabs do: the PRs with open findings at their current head (2 above,
  not 3); its hover says "PRs with open findings". No badge when none.
- Tests (test_pages My PRs test): the badge counts PRs (two PRs with 2 and 1 open findings: badge 2); no two findings' boxes overlap (bounding boxes), every element inside the card's
  width at 1240 and 390 px, a code box has no horizontal scroll (scrollWidth ≤ clientWidth), the band heading text;
  every theme's contrast; shoot.py look at both widths.
