---
name: least-code-same-features
description: "Aim for the least code and moving parts for the same features and the same big picture; cut accidental complexity, never features; radical steps are fine when they reach a simpler place"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 8765c77a-4cce-43dc-ab6a-ea2ba801c010
  modified: 2026-10-30T15:42:16.911Z
---

Judge a design by the code, libraries and moving parts it needs for the features it keeps: the features and the big
picture stay fixed, the accidental complexity (what our own solution adds) is what should shrink. A balanced result
can take a radical step (tonight: the move to Rust). Never cut a feature just to cut code.

**Why:** the maintainer, 2026-10-29: "I like deleting code more than adding", then, to make it exact: "there's always
a balance, a sweet spot, but sometimes a balanced aproach requires radical measures ... less code means less bugs
and less to maintain, but it doesn't mean less features, or less 'big picture' view". Brooks's split (No Silver
Bullet, 1986): essential complexity stays, accidental complexity goes.

**How to apply:** in a proposal, say what it adds and what it deletes (with numbers), and show the features stay the
same. Example: the in-page terminal gave way to the user's own terminal (`prw attach`): same watch, open and type,
minus 492 KB of xterm.js and the page's terminal code. Related: [[reuse-tested-designs]].

A mockup or build that replaces a screen lists the old screen's features first and checks each one is drawn before it
is shown. Round 3 of the egui board (2026-10-29) left out four that the terminal board had, and the maintainer found
each on the live window: the Usage card's Day view ("there's no day view, or am I mistaken?"), a day's split by who
on hover, un-VIP on a VIP row ("VIP item has a VIP button?"), and the gate's daily steps.

A scope line ("one job") is no licence to cut the ways you reach that job. 2026-10-30, after "my app does just one
thing", I proposed cutting the chats, the session's screen view and teammates' reviews; the maintainer: "why are you so
eager to get rid of chats? user is talking to the app or a ticket or a pr directly, instead of context switching", and
reviews were "the main reason for the app". Test each cut against "does it make them switch context, or lose the app's
first reason"; if yes, it stays (DECISIONS "PR Watch is one developer's tool", Then 2026-10-30).
