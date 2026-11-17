---
name: the-devboards-read-moves-to-rust-in-parts-until
date: 2026-10-30
section: how-we-build
state: in force
---

# The devboard's read moves to Rust in parts until the window starts no node: each part typed, wrong values shown in red, tested on real files (2026-10-30).

Three time-tested patterns, one plan. The strangler fig, finished (Martin
Fowler): what node's read still gives the window moves to dev/board-window/src/reader/ part by part. Each part deletes
its TypeScript twin. The last one deletes the reader, its agreement test and the window's node call, and keeps
/progress as a Rust command. Parse, don't validate (Alexis King): each part reads into Rust types once. A missing
field or an unknown value shows in red where it belongs. It is counted in the header beside "Nothing stuck", never as
a blank, a zero or an empty list. Don't mock what you don't own (Freeman and Pryce). A reader's tests run on a temp
git repo and real state files, never a faked git. Part 1 is every lane's Done (tools item done-for-every-lane). Why:
the maintainer, "how do we introduce reliability and robustness into the devboard?", "maybe a design pattern,
architecture pattern, or something time-tested", then quiz "All three as one plan". That night: Tools' Done empty for
five days with no error (its test checked for the broken git command itself). The Source cells were blank on a value
they did not know. The read half moved (the item "The board window reads the dev state itself in Rust" done, the
window still running node's read under it).
