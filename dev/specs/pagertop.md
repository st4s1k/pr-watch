# The pagers sit on top of their lists

The maintainer: "move this to the top, it moves around when I click next because the size of the card changes".
A page of Recent (and of Activity) can be shorter than the one before, so the pager under the list jumps and the
next click misses.

- Recent: the pager (`#pager`) goes above `#timeline` inside the same `.panel`; its line moves from `border-top` to
  `border-bottom`.
- Activity: the pager (`#actPager`) goes between the filter bar and `#actList`; its padding `0 0 8px`.
- Nothing else changes: same buttons, same keyboard focus after a click, hidden when there is one page.
- Test: the pager comes before the list in the page (both), in the existing dashboard page test module.
- Small UI change: one shoot.py look at Recent with several pages. No DECISIONS rule. CHANGELOG under Changed.
