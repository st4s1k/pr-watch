# My PRs card, opened: whose move, where it stands, open items by owner

The maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little
structure", then "yeah have a combat" (a critic and a rival designer argued over a first proposal,
mockups/mycard-scan), then on the stage strip "doesn't look polished", and "now looks better" to the redrawn picture.

Picture: ~/.pr-watch-dev/mockups/specs/mycard-owners-accepted.png (source mockups/mycard-rival/: body.html, extra.css with the exact values;
#195 with one stuck owner, #194 with three owners). Build to it. It keeps the card structure (memory card-structure,
DECISIONS on the opened card's named parts): a sentence first, an owner per open item, named parts in a muted left
column, every clickable thing blue, no pills.

Builds after the queued "A stuck finding has no session picker of its own" and "The session's name is its own
picker", and on them: no stuck line under each item, the name is the picker.

## The parts, one build each

### 1. The sentence and the stage strip
- Under the title row, one sentence says whose move it is, with the owner's name as its picker and the one action
  right after it: "API-3937 ▾ has not answered 4 findings for 49 min. Open terminal"; "Your move: the build check
  failed on a flaky test. Re-run it · API-023-billing is on the other 2"; "Nothing waits: merges when approved".
  It replaces today's state sentence and the Session part.
- The stage strip under it: Review, Fix, Push, Merge in four equal columns on a faint surface (the accepted My PRs
  stepper's way: dots on one line, the line between two running from dot edge to dot edge, the name and one fact
  centred under the dot). Done: green dot, solid green line after it. Now: red with a soft halo when stuck, blue with
  a halo while someone is on it. Ahead: a hollow ring, dashed line, the name muted. Facts: "17:23 · 4 found",
  "0 of 4 · stuck", "after the fixes", "1 approval" / "the check, 1 approval". Not the switches: no switch in it.
- The facts that lived in the Session part and are not in the sentence: "sent at", "not delivered", the other
  sessions on the ticket: in the owner's group head (part 2), and "N others on this ticket get nothing" behind a blue
  fold with words, only when there are others. Never in a hover only (the phone has none).

### 2. One list of open items, grouped by owner
- The Open part lists every open item: findings, teammates' comments (from the "From reviewers" group), failing
  checks, conflicts with main. One row each: a mark (◆ critical red, ◆ major amber, ○ minor; ☐ a comment; ✕ a
  check; the conflict's own), its ref (f1, c14701, check), a title, where (file:line, "description"), and a blue ›.
  The severity word stays small and muted before the title ("critical"), not by colour alone.
- Rows are grouped by who owns them, each group under its owner and state, one coloured left edge: "API-3937 ▾ ·
  told 23:10 · no answer" (red when stuck), "API-023-billing ▾ · on it 3 min" (blue), "You" (amber), "The review ·
  asks you" (amber). A row whose clock differs from its group's says its own at its end ("stuck 22 min", "review
  replied 22:11", amber when it asks).
- Actions on their own row: Re-run on a failing check, the conflict's Solve.
- Settled items fold into one blue line that names each one: "› 2 settled: f5 fixed, f6 not relevant".
- Checks, Merge and Review stay named parts, one line each: "✓ all 10 passed" / "✕ 1 failed · 9 of 10 passed";
  "waits for 4 open items and 1 approval"; "AC 4 of 6 met · 1 partly · 1 missed  › The review: summary, criteria,
  what it did".

### 3. An opened row
- A click (or Enter: rows are buttons with aria-expanded) opens the row under itself: the item's full text, its owner
  line, the newest 3 replies of its thread (older behind a blue fold with words), the status menu (Done, Not relevant,
  Left as is), Copy as prompt, Send to my session, and the fix or suggested words behind their blue fold.
- The phone (below 560 px): the file goes under the title as a muted second line; the strip keeps its four columns
  and drops the facts to one word; the named parts stack as today.

### 4. Titles from the review
- pr-review writes a `title` per finding, at most 8 words, the point first ("AC 3 is not met: an empty cap is still
  refused"), kept in self-review/<repo>/<pr>.json and the review record. A finding with none (older ones) shows its
  first sentence on up to two lines, never cut with "…". Teammates' comments: their first line; checks: the check's
  name and the failing test.

### 5. The rest
The tour's stops for the card, the gallery's states (one owner stuck, three owners, a review running, clean and
approved, conflicts), the docs, DECISIONS (the opened card's entry, the parts entry); `dashboard_bytes` by what it
adds. Tests per part: the sentence for each state, the strip's stages, the groups and their order, a row's own
clock, the settled line, the opened row's contents and keyboard, the phone, the title and its fallback.
