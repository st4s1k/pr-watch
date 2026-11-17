---
name: next-goes-through-the-prs-that-wait-for-you-and
date: 2026-10-03
section: product
state: in force
---

# Next goes through the PRs that wait for you and are not seen yet, one at a time, on the same cards: Ready for your approval, then Your turn, each oldest first.

No new view. The order is counted when the round starts. Before a
round, the first card of that order and a card a notification opened show "1 of 5" and Next ›. In a round only its
card has them, lit, with Skip and Open on GitHub beside its own buttons. "then Your turn" names the band that comes
next. Next and Skip change nothing on GitHub. A PR that leaves the two bands before its turn is passed over. A new one
joins the end. The round's own card leaving after your Approve or Review now moves the light on by itself. Only what
the server took counts. After the last: "All seen" ("Nothing left" only when both bands are empty), "5 of 5: 2
approved, 1 reviewed, 2 skipped", where the skipped ones are now, and Back to the list. One PR alone in the two bands
has no round, with no "1 of 1" and no Next. Choosing All or a repo's tab ends a round; My PRs keeps it. The page grows
about 14 KB (ui/nextround/): dashboard_bytes raised.
Why: the layouts investigation (2026-10-03), "Unanimous" 2; the maintainer (2026-10-08) picked it. Then "yes" to
the mockup's panel 2 (layouts-picked) Lone PR and
the end's title: "yes" (2026-10-15). That was after Next on a lone PR ended the round with "Nothing left" while it
waited.
Then (2026-11-06, the dev chat added it) Next walks only the PRs not seen. Was: every PR in the two bands. A PR is
seen once a finished round has passed it, or once you press its New label. The seen ones are kept in the browser
(one key). A PR leaves them when it leaves Ready and Your turn, so it is new again when it comes back. A skipped PR
that gets a new push stays seen. Two or more new PRs bring Next back; one new PR beside seen ones has none, as a lone
PR has none. Each new card has a small green New button in its title line. Under the pointer or focus it reads Mark
seen (same size); a click makes the PR seen without opening the card, and Next's count follows. Before any round has
finished, a PR is new when it was opened under 24 hours ago (its opening time, not its last push). The page grows
about 2 KB (ui/nextround/): dashboard_bytes raised.
Why: after a full round the page still offered Next on the skipped PRs, though nothing in the list was new.
