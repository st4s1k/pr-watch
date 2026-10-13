# Release notes: a tag on every line, wrapped lines joined

The maintainer, on What's new for v1.24.3: "a little bland isn't it? earlier I saw added, changed, and so on tags".
v1.24.3's CHANGELOG section ("What a review may do, per repo and author ...") has bullets that start with other bold
words ("**Rules** in ⚙ Settings", "**Full review**", ...) instead of **Added** / **Changed** / **Fixed**, so no tag
shows; its bullets are wrapped over several lines, and What's new shows each wrapped line as its own paragraph. It also
made bin/release.sh cut a patch (the minor bump looks for **Added**).

Fix:
- Rewrite the v1.24.3 section in the house format (each bullet one **Added** / **Changed** / **Fixed** tag, then the
  text; e.g. Added rules per repo/author/group, Added Comments only and Not reviewed, Changed: approval is manual by
  default ("Ready for your approval" with Approve), Added: presets carry groups and rules, Changed: end-pass refuses
  what a PR's settings forbid). Same facts, nothing added.
- The What's new renderer (and the update dialog, the GitHub release body is plain markdown already) joins a
  bullet's indented continuation lines into the bullet, so wrapped bullets read as one paragraph.
- A check that keeps it so: every bullet under a "## vX.Y.Z" or "## Unreleased" heading starts with **Added**,
  **Changed** or **Fixed** (test_decisions or a CHANGELOG test), and ship.py (pr-watch-tools) refuses a section
  without them — say in the item's commit message that ship.py was not changed (it is outside the repo); the test
  is the guard.
- Tests: the renderer joins a 3-line bullet into one; the v1.24.3 section passes the format check; an untagged
  bullet under Unreleased fails it.
