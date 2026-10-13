# "Fixed since" stays open

The maintainer (2026-10-02): "when I expand fixed since spoiler it closes shortly after".
Cause: My PRs is drawn again from scratch (renderMine sets `$("prs").innerHTML`) at every status read, and
findingsHtml writes `<details class="fixedlist">` without `open` and without remembering it. Every other folded part
of the page already remembers its state (Quiet and Not reviewed: quietOpen / skippedOpen; Errors: errOpenDetails,
errResolvedOpen; the code boxes: codeShown).

Build: remember each card's "Fixed since" open state the same way (a Set keyed "repo#pr head", as codeShown), draw it
with `open` while it is in the set, update the set on `toggle`. A new head (a new review) starts folded again.
Test (pages, headless Chrome): open "Fixed since", let the page draw again (a status read), it is still open; fold it,
it stays folded. Check there is no other `<details>` drawn from a refreshed page without its state kept.
This is the code the queued "My PRs: room to breathe…" item reworks: keep the remembered state when that one lands.
