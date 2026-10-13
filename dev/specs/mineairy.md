# My PRs: room to breathe, a colour per state, every card folds

The maintainer (2026-10-01), on the My PRs page: "myprs are too crammed, it's blending everything together
color-wise as well". Seen: every card has the same blue edge and grey text, so "nothing found", "1 finding" and a long
summary look alike; a clean PR's card carries a three-line bold summary and a folded "Fixed since" list; the gaps
between cards and between a card's parts are tight; the band heading is all caps.

**The look is picked: build to `specs/mineairy-accepted.png`, columns 2 and 3** (column 1 is the page today; the
HTML beside it has the exact CSS used). No new mockup, no WAITING.
The maintainer, on it: the grey word is "Queued"; "I want all of them to be collapsible".

- One colour per state, on the card's left edge and a small state word (plain coloured text, no pill) left of
  "#N · time" on the card's first line: amber "1 finding" / "3 findings", red "Behind main" / "Conflicts", blue
  "Reviewing" (with the spinner), grey "Queued" / "Not reviewed yet", green "Nothing found". Colours from the theme's
  tokens (--amber, --red, --blue, --muted, --green); every theme's contrast checked by the tests.
- Order: cards that need you first (findings, then behind main / conflicts), then reviewing, queued, not reviewed,
  clean ones last.
- Every card folds: a › before the repo tag opens or folds it (the whole first line is the click target, except the
  title link and the buttons). Folded, it is one line: repo, title, state word, "#N · time", and its button (Stop,
  Go first, Review now). The page opens with the cards that need you open and the rest folded; a click is remembered
  on this page until the card's state changes (a new state word opens or folds it by the rule again).
- Open, under the first line: "184 lines · reviewed at a1b2c3d" muted; the summary in normal weight, muted, one size
  smaller; each finding its own block (amber left edge, faint background, space around it); the file name bold with
  its folder small and muted; "Fixed it? Commit and push…" and Copy all as prompt on one line at the bottom.
- Gaps: 16 px between open cards, 8 px between folded ones.
- The band heading "My PRs 6" in normal case, with one short line under it: "2 need you · 1 reviewing · 1 queued ·
  2 clean · private, nothing goes to GitHub".
- A #my-prs/<repo>/<n> link opens that card (and flashes it) even when the rule would fold it.
- The tour's My PRs stop follows the new page (states, the fold).
- Add the decision to DECISIONS.md in the same commit: "My PRs: a colour and a word per state, what needs you first,
  every card folds", with the maintainer's words above as its why.
