---
name: the-rust-move-is-ripped-off-like-a-bandaid
date: 2026-10-30
section: how-we-build
state: in force
---

# The Rust move is ripped off like a bandaid (2026-10-30).

No Python spending until the switch. The tests runner,
the tests job and the bug runner are paused (Python tests and fixes for code that goes at the switch). A bug the
maintainer hits is built on their word. The Rust lane builds straight from the spec, with no plan session and no
review session. It has one end-to-end test per item, which runs `prw` as a program with the fake gh. Unit tests are
only for the state machine and the time math. Its items push to main with no release and no wait on the other lanes.
Only the switch releases. The plan's items merge into about 12. Was: about 3 weeks, each Rust item with an Opus plan,
a review, its own outside tests and a full release. Why: this week's builds cost about 235 M units. Python test fixes
cost 34 M, Python bug fixes 92 M, plan sessions 60 M. The maintainer, 2026-10-30: "3 weeks is too long, I believe you
can do better with less usage, what are you testing everything?", then quiz, all four cuts, and "make it quick and
painless like ripping off a bandaid".
Then (2026-10-30): one more kind of test. Every irreversible act prw does gets its own outside test, on top of the one
end-to-end test per item. The acts are a git push with a lease, a rebase's force push, a merge, a GitHub comment or
review post and a Jira write. The unit tests stay for the state machine and the time math only ("Every irreversible
act has its own test, and the page's controls are listed before the switch"). The app's own UI after the switch stays
HTML and CSS (htmx cards in a Tauri window), not native egui. With hot reloading, its changes are made live on the
real page, with no mockups first. The dev board stays an egui window.
Why: the maintainer, 2026-10-30: "I like native, and I feel icky about desktop apps being web apps", then quiz
"Keep htmx + Tauri", "I also like hot reloading, no need for mockups", "egui is too limited, after all CSS and HTML
are very documented and evolved style-wise".
Then (2026-11-06): a Rust lane push whose commit changes a file the app ships is released right away, like an app or
bugs push. It needs no "rust-switch" word. The Rust app is the one people run now (v1.304.0), so "no release, only
the switch releases" no longer holds for releases. Kept: the cut skips when no shipped file changed, and the
watchdog's cut 3 h after the newest tag as the backstop. The maintainer picked it on 2026-11-06 (topic
release-not-cut). Why: a Rust fix sat unreleased until the 3 h cut, though nothing in a release step spends Claude
usage.
Then (2026-11-07, 22:37). The watchdog cuts 1 h after the newest tag, not 3 h, so a hand push goes out within
about an hour. The Settings commits of 02:22 to 03:33 that night went out only with the 03:52 app push. A fix
session inside a ship runs while the usage gate is shut, and only the start of a new build waits on the gate. A held
fix would leave a paid build unshipped for hours, and one fix costs under 0.02 % of the week. The maintainer, "yes
both" (topic release-not-cut).
