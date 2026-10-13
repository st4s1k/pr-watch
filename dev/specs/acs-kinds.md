# The card calls the ticket's criteria what the ticket calls them, and says when it has none

The maintainer, 2026-10-10, on My PRs' "AC 6 of 7 met": "how do you know about ACs in my prs cards?", then "and if
the ticket doesn't mention ACs or they use other format for ACs or call ACs something else?", "coudl be more
polished", and, on hearing the review reads the tests but never runs them, "then maybe those aren't ACs, to not
confuse them with ACs from actual ticket", then "yes" to the picture.

Picture: specs/acs-kinds-accepted.png (source mockups/acs-kinds/: gen.py, extra.css with the exact values). Build to
it. Four cards: 1 numbered criteria, 2 no numbers in the ticket, 3 called something else, 4 none at all.

Today: no code reads the ticket. The private review's Claude decides what counts as a criterion. It numbers unnumbered
ones itself (the card's "AC 2" is not the ticket's), calls a "Definition of done" "AC", and with no criteria at
all may build some from the description; the card then shows "AC 3 of 3 met" for criteria the ticket never had.

## The rule

The card says "AC" and a number only when the ticket does. Everything else uses the ticket's own name and order, or
says there are none. Nothing is made up.

## The review (bin/myprs/criteria.py: FILE_PART, RULE, start_lines(), table(); bin/selfreview.py)

- Criteria are only what the ticket (or, when it has none, its parent) lists as such, under any heading:
  "Acceptance criteria", "Definition of done", "Requirements", Given/When/Then. Never built from the description.
- The findings file gets "acs_from": that heading as the ticket writes it, and "acs_key": the ticket it came from
  (the ticket's key, or its parent's). "acs_numbered": true only when the ticket numbers them.
- Each row's "says" is the ticket's own words (cut at 600), not a summary, so each row matches a line in Jira.
- Each row's "ac": the ticket's number when numbered; else its place in the ticket's order ("1", "2" …), kept as the
  key findings name, never shown on the card. A full review rebuilds them in the same order.
- No criteria anywhere: "acs": [] with "acs_from": "" and the record says "noCriteria": true. self-end accepts it.
  The review checks against the description, as with no ticket.
- A recheck keeps "acs_from", "acs_key", "acs_numbered" and "noCriteria" unless the ticket changed (table()'s rule).

## The card (dashboard/ui/criteria/criteria.js and .css)

- Summary of the fold: "AC 2 of 3 met · 1 partly" when the heading is acceptance criteria (any spelling); any other
  heading: "<heading>: 2 of 2 met" ("Definition of done: 2 of 2 met"). The counts after it as today.
- Rows (picture's .mk-r): the ticket's number, or a muted bullet when unnumbered; the ticket's words; the verdict on
  the right (met green, partly and missed red, out of scope muted); a gap's number or bullet red too. Under it, muted
  12.5 px: file:line (a link at the head read, not underlined), the test name in mono, or "no test"; a missed one
  "Not in the change". No left bar per row.
- The fold's last line, muted 12 px: "From API-4590 · Acceptance criteria" (the heading in the text colour).
- No criteria: no fold; a line in the Review part under the summary: "API-4673 has no acceptance criteria · checked
  against the description" (the key in the text colour, the rest muted; nothing blue: it is not a link).
- A review from before this ships (no "acs_from"): as today, "AC" and its numbers, no source line.

## Also

- If "My PRs' opened card says whose move it is …" (specs/mycard-owners.md: Review one line) is built first,
  the fold and the no-criteria line sit where that design puts the criteria; only their content is this item's.
- If "Start on a ticket" part 6 (the ticket's card: the criteria) is built by then, its criteria follow the same
  rule; if not, its build takes it from here.
- Tour: the My PRs "Review" stop ("The review's summary and criteria, then one line on how it went.") still holds;
  change it only if the build changes what it points at (≤4-word title, ≤15-word line, writing-std).
- DECISIONS: add to "The first private review goes through the ticket criterion by criterion": the card names them
  as the ticket does, numbers only the ticket's, "<KEY> has no acceptance criteria" when none, rows in the
  ticket's words. Why: the maintainer's words above.
- Tests: tests/test_selfcriteria.py and bin/myprs/tests/test_criteria.py for the new fields, the no-criteria record
  and the recheck keeping them; tests/test_components.py for the four cards and an old review.
