# Settings → Repos & rules: each rule reads as a sentence; groups one line each

The maintainer (2026-10-06), on the Rules section: "btw this section is not pretty UX/UI-wise" (rows of uneven boxes,
the third rule wrapping its last dropdown and Remove onto a second line, "as above" unexplained, the groups one tall
column), then picked B of two mockups: "B, queue it". Look, accepted: `specs/rules-accepted.png`, right column (B).

## Rules

- Each rule is one row that reads as a sentence, the setting words are its dropdowns (dotted underline, no boxes):
  "In <repo>, PRs by <author> get <level> · approval <…> · conflicts <…>"; Not reviewed reads "… are Not reviewed"
  and shows no approval or conflicts; approval shows only where a review can approve (as today). "Any repo" reads
  "In any repo"; an empty author reads "anyone", muted and italic; a group is its name, a login its login.
- A setting left to the level above reads "default (<its value now>)", muted: "default (on)", "default (manual)"
  (this replaces "as above", and the queue item "A rule's 'as above' says what it follows and the value it gets",
  folded in here: its hover names where the default comes from, "Settings → Reviews → Suggest how to resolve
  conflicts with main" or "the auth rule", recomputed as the other levels change).
- A rule that wins over another for some authors says so under it, muted: "wins over the rule above for acme".
- × at the row's end removes it (no "Remove" word); "+ Add rule" a link under the list.
- Rows never wrap a dropdown onto a line of its own at Settings' width; below 700 px the sentence wraps as text.

## Groups

- One line per group: its name, then its members as one muted line ("pat-chen, morgan-hill, …", cut with …
  when long), Edit, ×. Edit opens the member list under it (each login with ×, "+ add a GitHub login" with the same
  datalist as today) and the button reads Done. "+ Add group" a link under the list.

## Kept

Everything the section does today: the same config (`rules`, `groups`), the same checks and their red lines, the
datalists, the approval box only where a review can approve, values dropped on Save where they cannot apply.
DECISIONS "The approval is said in two words" keeps auto approve / manual approve; its "as above" becomes
"default (<value>)" with the maintainer's words. Docs (Settings → Repos & rules) and the gallery's states follow;
the tour's Repos & rules stop names the sentence rows.

## Tests

Plain functions for the words: each rule's sentence, Not reviewed's short form, "default (<value>)" from the levels
above and its source for the hover, "wins over" for a more specific rule. One page test: the three rules of the
mockup render on one line each at Settings' width with no dropdown on a line of its own, Edit/Done on a group, ×
removes, Save writes the same config as today.

## A new control

The dropdown that is a word in a sentence (dotted underline, no box) is new to PR Watch (the maintainer: "btw thats a
new style there isn't it?"). It lives only in Rules for now, as one component (`ui/wordpick/`, with its gallery states:
closed, open, focused, "default (…)" muted), so the restyle item ("PR Watch takes the dev board's look") can adopt it
or drop it in one place. Keyboard: Tab reaches each word, Enter or Space opens it, as a select does.
