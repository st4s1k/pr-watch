# The tour shows an example where the page has nothing to show

The maintainer (2026-10-01): "if there's nothing in YOUR TURN the tour should provide an example during the tour and
other stuff like that". Today a stop whose target is missing is dropped (`TOUR[part].filter(step =>
tourTargets(step).length)` in dashboard/index.html): with no PR in Your turn, the tour never shows a card, its pills,
its buttons or the review line, which are the parts a new user most needs to learn.

Build:
- For each stop whose target is missing, the tour puts an example in its place for that stop only: a sample card in
  Your turn (a made-up PR "#123 · Add a retry to the payment call · 42 lines" with a CI pill, an Approve and Review
  now), a sample My PRs finding, a sample Recent line, a sample row in the review line, and the like for every stop
  that can be empty. Each sample carries a small "Example" tag, its buttons do nothing, and it is gone when the tour
  moves on or ends (also on Skip, Escape, a reload). Nothing of it is ever sent to the server.
- The tour card says it: "An example: your turn is empty right now."
- Real data wins: a stop with a real target uses it, as today.
- Samples use the page's own render functions (card, pill, finding) with fixed sample data, so they always look like
  the real thing in every theme.
- Tests (test_pages, tour): with no PRs at all, every stop is shown, each with its example and the "Example" tag; the
  samples are gone after the tour (no element left, no request sent); with real PRs no example shows.
