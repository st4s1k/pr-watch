---
name: others-prs-are-two-line-rows-like-githubs-the
date: 2026-10-24
section: product
state: in force
---

# Others' PRs are two-line rows like GitHub's; the waiting bands show a line per PR at any length (2026-10-24).

Line 1: the state mark, the title, the checks mark (× red, `✓` green, only when the checks ended), the … menu at the
right. Line 2, muted: repo, #number (the link), by author, age, the state words in the state's colour, without the
band's name ("your 2 comments are open"). Nothing sits in columns at the right. Author's turn, Reviewing now,
Queued, Quiet and Not reviewed are always closed rows with the caret; a click opens the card. Your turn and Ready
stay open. The notes, facts (Stale main, Conflicts, failing checks, `→ base`, level) and queue notes are the card's
body, under the row. Code: `prRow.row`, `prRow.line`, `prRow.opened` (`ui/prrow/`), `ui/bandfold/`. My PRs'
cards (`ui/minerow/`) are not part of this.
Why: on 2026-10-24, the maintainer found the separator unclear, wanted collapsible content instead of seeing everything at once, and pointed to GitHub's simple structured rows. They picked collapsing except needs-you and A of ~/.pr-watch-dev/mockups/review-rows-github/.
