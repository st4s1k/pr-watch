---
name: the-board-windows-lanes-read-as-a-tree-with-an
date: 2026-10-30
section: how-we-build
state: in force
---

# The board window's lanes read as a tree with an icon each, pinned titles and "after <item>" (2026-10-30).

Each
lane's sections sit one step in under its header. A thin guide line runs from the header's chevron to the lane's end.
There are 10 pt more between lanes. A 16 pt Lucide icon starts each lane's name (Tools a wrench, Rust a cog, Bugs a
bug, Features an app window, Tests a flask). No colour per lane. Colour is for state only. While you scroll, the stack
stays pinned. The stack is the lane header, then its section (In flight, Queue, Parked, Later), then a table's column
row. Each is pushed up by its own end. The pinned column names line up exactly with their columns. A row whose needs
are not done shows "after <the last item it waits for>" in place of its place number. It sorts after that item.
Changed 2026-11-02: each row shows its place 1 to N in the order shown (1 builds next). "after <item>" is a small
grey note after the title. The building item sits under In flight. VIP is one divider "VIP · N" instead of a pill per
row. Kind shows only when it is not "bug" (the maintainer, on the Rust Queue table: "yes, place 1 to
40"; queued as `devboard-queue-table-reads-plainly`). Then (2026-11-03): Kind stays as it is while nearly every row
is "bug". It fills once the kind parity marks the Rust copy work, so only real bugs stay blank (items-kind-parity).
The maintainer: "yes". Then (2026-11-04): Kind shows for every kind, a bug too (8b60e6a14). Confirmed: the
maintainer, 2026-11-04 01:58: "should always display value, not blank for a bug". Why: the maintainer, 2026-10-30:
"hard to distinguish which queue is which quickly visually, I'm wondering with
my eyes trying to find the title, maybe the title is not the only thing that can be helpful for visual navigation";
on the mockup: "I also like the chevrons and lines creates a clear separation and direction to follow", "how about
pinning every title up to the visible content?"; then quiz "Queue C2". Queued as `board-lanes-look`.
Then (2026-11-03): a VIP waits for the items it needs. Those items count as VIP too, all the way down and in any
lane, while it is queued (tools item vip-waits-for-needs-and-lifts-them). Was: no rule said what a VIP does with its
needs, and the Rust runner built it first. Why: on 2026-11-03 the Rust lane was about to build parity check part 3
before part 2.
Then (2026-11-04): a VIP row gets a 2 px violet bar at its left and a faint violet tint, also when sorted. No label
or blank rows; the Queue head says "5 VIP" (tools item devboard-vip-bar-and-tint). Was: the divider "VIP · N" and a
blank row per group. Why: the maintainer, on the Rust Queue: "are those multiple stacked tables?"; quiz on
~/.pr-watch-dev/mockups/board-window/vip-looks.png, "1 Bar and tint (Recommended)".
Then (2026-11-05): In flight shows a VIP item with a VIP pill right of its title and a violet progress bar. The
"Building" line shows them too. The item is found by its id (~/.pr-watch-dev/mockups/board-window/vip-in-flight.png). The "no
label" rule is about queue rows only. Why: the maintainer asked to see at once that a VIP item is building; by hand,
the comfort pause lifted for this one change.
Then (2026-11-05): In flight finds a VIP item by its id, so a part title and builder 2's item show the pill too
(04904ef42). Was: found by title, and no item being built ever matched. Why: the maintainer saw no pill on part 7
of 8 of a VIP item.
Then (2026-11-08 04:04). A VIP builds past a shut usage gate, and the first item that is not VIP shows the pause. It
gets the amber mark and "goes on HH:MM". The VIP rows above it stay unfaded. Why: the maintainer saw no pause line
at all while a
VIP built, and said "first in line non VIP should be paused if runners are paused by usage". Built in 754accd6d and
5891c020a. Was: the VIP start ended the pause on the devboard, and the mark went on row 0 only.
Then (2026-11-08, the dev chat added it): the pause also stays when the runner's wait ended on a gate change. The
runner
now says `VIP "<title>" builds past the shut usage gate` (pass.ts vipPastGate), and the devboard keeps the mark from
that line until a line that ends the pause. Was: "gate changed: going on" ended the pause, so the mark went away at
the
groom and the VIP build while the gate was still shut. A lane's pill says "Grooming" (green, busy) while its runner
runs a groom session. Why: the 12:03 screen, Tools lane "Idle" during the groom and no pause mark.
Then (2026-11-16 23:43): a VIP no longer builds past a shut usage gate. It waits like every item and keeps its place
first. Why: on 16 Nov the week ran 12.9 points ahead of the calendar and was set to run out on Thursday. The gate held
the other lanes, but two VIP items kept building past it, and the refactor one alone took about 6 % of the week a day
(topic usage-smooth). The maintainer, 23:43: "your pick" on [usage-smooth-4], where the pick was that VIP items wait.
Was: a VIP built past the gate (2026-11-08), and its parts did not wait for usage (2026-11-16 14:58).
Then (2026-11-11 11:50): an idle lane's header names the item that really blocks. The read follows the needs down
the chain. A parked blocker that waits for the maintainer reads "Idle · waits for your answer on <item>", and the
row note reads "after <item> (parked)". Why: the refactor lane stood since 03:45 on parked machine-shape, and its
header named app-root. The maintainer had to ask "what does this wait for". "rest ok" to [refactor-wait-2] to
[refactor-wait-4].
Then (2026-11-14 11:55): a topic can be VIP. Its State line holds the word VIP and names the block. A VIP topic comes
first in the start list, /topics, the hand-over and the devboard's Topics section, after a job blocker. Every item
that names it in a Topic line is VIP. A topic is VIP on the maintainer's word. It is also VIP when it names a block.
The blocks are a parked item no runner brings back, a lane that cannot build, and a red main or waiting release. The
dev chat
marks it without asking. The release chain marks its fix for a red suite VIP, so the fix starts at once. The tools
check runs the code-shape test when the devboard's code changes. Why: a tools clash stayed parked 90 minutes on
2026-11-14, and main stayed red 55 minutes, 46 of them at the usage gate. The maintainer, 09:30: "the topic
should've been VIP". "yes to all" to [vip-topics-1] to [vip-topics-5]. Items vip-topics-from-dev-topics and the
tools check item.
