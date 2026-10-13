# Your own PRs never hold up the others' reviews

The maintainer (2026-10-01): "I don't want my PR to block PR reviews by making them wait their turn". Today a private
review (My PRs, bin/selfreview.py) takes the same line as the passes on other people's PRs (smallest first, Review now
ahead), so it can start before a teammate's PR and make it wait.

Build:
- The line (bin/background.py, the order the next pass is picked in, and every place that computes a PR's place):
  all passes on other people's PRs first, in today's order; private reviews only when none of those waits. Among
  private ones: Review now first, then smallest first.
- A private review that already runs finishes (passes are never stopped for another); the PR that came in meanwhile
  starts right after it.
- Review now on a My PRs card: it still starts at once when nothing else waits; otherwise its card says "In line ·
  after the others' reviews (N)" at once, never silently.
- Limits stay as they are (size, daily limit).
- DECISIONS.md: the My PRs rule's "It takes the same line and limits as the other passes" becomes "It takes the
  same limits, and the line only after every pass on other people's PRs", with the maintainer's words.
- The review line panel (if built already) and each card's place follow the new order. README and tour words that
  say otherwise.
- Tests: a queued private review and a teammate's PR that comes in later: the teammate's starts first; a private
  Review now with a teammate's PR waiting: In line after it, said on the card; nothing else waiting: it starts at
  once; a running private review is not stopped by a new teammate PR.
