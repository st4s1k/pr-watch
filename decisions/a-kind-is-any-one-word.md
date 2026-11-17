---
name: a-kind-is-any-one-word
date: 2026-11-04
section: how-we-build
state: in force
---

# A kind is any one word (2026-11-04).

The maintainer, 2026-11-04 01:18: "kind should allow Other/Custom enum with a
string value, so that parity isn't hardcoded, especially after rust migration is done". Then "yes" (01:19) to these
rules. Any one word of lowercase letters and hyphens is a kind. The six known ones (bug, parity, behaviour, feature,
docs, polish) keep their order inside a size. An unknown word builds after polish in its size. The devboard shows the
word as written. The item check (`item.ts`), the order (`order.ts`), queue-add and the devboard's `Kind`
(`Other(String)`) follow. An empty or two-word kind is still refused.
One bad hand-written file no longer blocks the queue sync. The good files are committed. The refused one is left out
with its own error row, and its `.md` is never deleted as a stray. A file with only a wrong lane takes the lane
from its folder.
