# My PRs: the "Fixed since" list reads like the findings

The maintainer (2026-10-01), on a My PRs card with "Fixed since 2e15e05: 1" open: "this is ugly". The fixed item is a
plain bullet: the full repo path plus ":646" in one unbreakable run that goes past the card's right edge over the side
column (`infrastructure/adapters/persistence/src/test/java/.../BillingRecordRepositoryAdapterIntegrationTest.java:646`),
then "· " and the text. The findings above it already have the clean form (item "My PRs: the findings panel reads
cleanly"); this list was left out, and its test ran with the fold closed.

Build:
- The open "Fixed since <head>: N" fold uses the findings' form: per file, the file name semi-bold with its folder
  before it smaller and muted, wrapping anywhere, never wider than the card; each item with its "L646" line chip
  (link to the line at the head where it was found, when known) and the text under it in normal flow. Muted, with a
  small check before each item, so it reads as done, not as a new finding. No bullets.
- Same for any other list on the card that prints a path (look for `f.file` / `:line` built strings).
- Tests (test_pages My PRs): with the Fixed fold open, every element inside the card's width at 1240 and 390 px
  (the check the findings have, now also with this fold open); a fixed item shows the file name and the muted
  folder apart; every theme's contrast; shoot.py look at both widths with the fold open.
