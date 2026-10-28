---
name: least-code-same-features
description: "Aim for the least code and moving parts for the same features and the same big picture; cut accidental complexity, never features; radical steps are fine when they reach a simpler place"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 8765c77a-4cce-43dc-ab6a-ea2ba801c010
  modified: 2026-10-28T23:24:39.964Z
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
