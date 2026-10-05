# Docs: every part of the dashboard explained, with its picture

The maintainer (2026-10-01): "everything needs to be documented and explained with screenshots, well structured docs
... walkthrough is one thing, good documentation is another". docs/using/README.md is one long page with three
pictures; many parts shipped since have no picture (My PRs, the review line, Go first, the check pills, Errors,
Activity, the Logs window, What's new, the tour).

Build:
- docs/using/README.md becomes the overview (what you see first, where each part is) with one line per part, linking
  to a folder per part, each with README.md and its picture(s):
  header/ (chip, interval picker, Pause, Check now, Power, the switches), cards/ (bands, a card, its pills: red and
  amber checks, Stale main, its buttons: Review now, Go first, Approve, Stop, Close), my-prs/ (private review,
  findings, Copy as prompt, behind main), review-line/, repos/, recent/, errors/, activity/, logs/, menu-bar-panel/,
  phone/, themes/, updates/ (Update, What's new, auto-update, the restart), tour/.
  Each README: what the part is for and when you use it first, then each control, plain words; pictures 1240 wide
  (the panel 380, the phone 390), Spring Night theme (themes/: every theme), from the fixtures.
- menu-bar-panel/ gets one picture of every state of the panel side by side, numbered with a caption each, as the
  accepted mockup ~/Workspace/pr-watch-tools/mockups/panel/panel.png is laid out (empty; each tile picked: your turn,
  reviewing, queued, my PRs; errors inside the panel; the Shut down question; shut down). The maintainer: "I like
  this kind of preview, it would be nice to have it in docs for the menu panel when it is finished". Real screenshots
  of the finished panel from the fixtures, put on one sheet by the screenshot script (panel-states.png), retaken at
  each release. Built after item "The menu-bar panel, compact" (it comes earlier in the queue).
- Pictures: docs/development/make-screenshots.sh takes every one (named <part>.png or <part>-<what>.png), placed in
  nested folders, retaken by bin/release.sh at each release.
- The README's top part (the main README.md) keeps its three pictures, pointing into the new folders.
- From now on an item that adds or changes a part updates its folder and picture (as with the tour).
- Tests (test_docs): every folder has README.md and its pictures; every control in the header and every card
  button/pill kind is named in one README; links and pictures resolve; the script lists every picture.
