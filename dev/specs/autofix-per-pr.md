# Auto-fix per PR: a Fix button on the card; the switch only enables it

The maintainer (2026-10-06), after v1.77.0 ("pr-watch tells the Claude session on your PR's branch each new
finding", Auto-fix being the switch): "autofix should be per PR, a button maybe, and the toggle should Enable
Auto-fix, so that I would have some time to review the findings, maybe make some decisions on some of them, dismiss
some of them".

## Now

- **The switch** on the My PRs title reads "Enable Auto-fix" (`auto_fix.on`, off by default, as today). It sends
  nothing by itself any more: on, each My PRs card with open findings gets a **Fix** button; off, no Fix buttons.
- **Fix** (on the card's findings, next to Copy all as prompt / Send all): one press sends that PR's open findings,
  the ones not marked Done, Not relevant, Left as is or fixed locally, to the Claude session on the PR's branch (found
  as v1.77.0 finds it: one there, it; several, the one with the most recent discussion, the card's picker to switch;
  none, the button says "no Claude session on <branch>" and is greyed), with Auto-fix's instructions: fix each, run
  the repo's tests, stage the change, say so, never commit or push. The card then shows "sent to <name> at 12:41 for
  fixing (f1, f3)" and those findings count as sent (as Send to channel's do). A finding marked after the press is not
  taken back; the session hears the mark from pr-watch as today.
- **Each new wave waits:** a new private review's findings are never sent by themselves; the card shows them with Fix
  again. You read them first, mark or dismiss what you do not want, then press Fix.
- **Send / Send all** (no fixing): stay; they send the findings asking the session to list them and ask before
  changing anything (today's Auto-fix off words).
- The menu-bar panel: no Fix (as Send); the phone: none.
- DECISIONS "Auto-fix, next to Auto-rebase on the My PRs title" changes: the switch enables the per-PR Fix button and
  sends nothing itself; with the maintainer's words. The tour's My PRs stop and the docs (My PRs) say it; the gallery
  gets the card's Fix states (enabled, sent, no session).

## Tests

Plain functions: which findings a Fix sends (marked ones left out); the message's words with the fix instructions;
the switch off: no Fix and nothing sent by a new review; on: a new review sends nothing until Fix is pressed. One page
test: Fix on a card with three findings, one marked Not relevant: two are sent to the branch session (fake `claude`),
the card says sent.

## Follow-up: the button is "Auto-fix" and stays on for that PR

The maintainer, while the item above was being built: "I think the button on the card should say Auto-fix or
something like that, cause Fix may imply only this round of issues". Then "can be a toggle" and "doesn't seem like the
per PR card is a toggle". So there is no Fix button: the card has a toggle, drawn as the same switch as Auto-rebase
and Enable Auto-fix on the My PRs title (the gallery's switch, its label "Auto-fix"; off by default, shown only while
"Enable Auto-fix" is on): turning it on sends that PR's open findings
now (the ones not marked Done, Not relevant or Left as is) and then each new wave of that PR by itself; turning it
off stops the sends for that PR. You review a PR's first wave, dismiss what you do not want, then turn its Auto-fix
on. Kept per PR in the state folder (survives a restart); the card says "Auto-fix on · sent to <name> at 12:41
(f1, f3)". Each flip a settings.log line.
