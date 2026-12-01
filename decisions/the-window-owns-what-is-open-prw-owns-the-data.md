---
name: the-window-owns-what-is-open-prw-owns-the-data
date: 2026-11-23
section: how-we-build
state: in force
---

# The window owns what is open; the data code owns the data (2026-11-23; one process, 2026-12-01).

The egui window keeps every open or closed state of its own screens. That is a card's fold and its parts, a group's
title line, a PR reviews band, a My tickets fold and a story's rows. It keeps them in its layout file, beside the docked
tabs. A fold never pressed shows its starting state, as it did. The data code sends the data and no fold state. It
keeps no `open` of its own and has no store for it. A press changes the window's state at once, and no read of the
data changes it afterwards.
One process stays ("There is no server"). The loops watch GitHub and Jira and run sessions while the window is hidden.
The window draws and remembers how it looks. What a screen shows is the data's, and how it is laid out is the
window's.
Was: "Two programs stay": `prw serve` watched and ran sessions while the window was closed, and the window drew.
Why: the maintainer, 2026-11-23, saw a fold open, close and open again in the window. A press flipped the fold in the
window and told `prw`. A read of My PRs that had left before the press came back with `prw`'s old state, so the fold
closed. The next read brought the new state, so it opened. One owner for each state ends the bounce of every
fold. The program that draws a state keeps it. The web page kept its folds in the browser for
the same reason (DECISIONS "Each PR band folds at its heading").
