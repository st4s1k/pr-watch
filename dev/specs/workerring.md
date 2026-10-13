# Workers: a ring with the number and ▲▼, next to each queue's title

The maintainer (2026-10-02), on "Reviews at once" (built with a dropdown "2 at once ▾" in each queue's head): "for the
queue workers, 2 at once and so on, I want a big number and arrows up/down like OpenShift pod number configuration near
the title of the queue (up/down) N workers"; shown `specs/workers-accepted.png` (A, B, C), picked: "A".

**Build to column A of `specs/workers-accepted.png`** (the HTML beside it has the CSS and the ring's drawing).
- Each queue's head in the Review queue panel (PR reviews, My PRs): the title left; at the right a ring (40 px) with
  the number in its middle, one arc per worker (blue: busy, grey: free), then "workers" (singular "worker" at 1) with
  "N busy" under it, then ▲ and ▼ stacked. The dropdown goes.
- The arrows are the bare symbols ▲ ▼, bigger (about 15 px), no box or background behind them (the maintainer: "just
  the symbol bigger no need for the shape in the background"); blue on hover, greyed when they cannot go further.
- ▲ adds one worker, ▼ takes one away; 1 to 4; at an end its arrow is greyed with a hover saying why ("4 at most").
  ▲ goes through the usage warning already built (asks first, then quiet 1 day → 1 week → 4 weeks); ▼ never asks.
  Each press saves at once (the same action the dropdown used) and shows at once; a running review is never stopped.
- The menu-bar panel's queued list heads and Settings → Reviews keep their own controls; in Settings the field may
  stay a number, its help says "workers".
- Words: "workers" everywhere the user reads the number (the queue's head, the warning, settings help, the card's
  "2nd in line · 2 at once, both busy" becomes "Queued · 2nd · 2 workers, both busy"), "at once" only where it reads
  better in a sentence.
- Tour: the Review queue stop says the workers can be changed with the arrows. Tests (pages): the ring's arcs match
  n and busy; ▲ at 4 and ▼ at 1 greyed; ▲ asks (first time) and saves; ▼ saves without asking; the singular.
