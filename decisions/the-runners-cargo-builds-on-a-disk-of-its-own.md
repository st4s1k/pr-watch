---
name: the-runners-cargo-builds-on-a-disk-of-its-own
date: 2026-11-24
section: how-we-build
state: in force
---

# The runners' cargo builds on a disk of its own, whose fsevents log is off

The runners' cargo runs put their target folders on the builds disk: a sparse APFS image,
`~/.pr-watch-dev/prw-builds.sparseimage`, mounted without sudo at `~/.pr-watch-dev/prw-builds`, with
`.fseventsd/no_log` at its root. That covers the ship's check, the tests job, the release's tests and `prw-dev run check`.
Each crate builds in `<disk>/<work folder name>/<crate folder>/target`. `prw-dev run setup builds` makes and attaches
it; the runners' boot and the dev board attach it. While it is not mounted, cargo builds where it did, and
`prw-dev run health` says so in one line.

The main checkout's `prw-dev` stays in `dev/board-window/target/release`: every hook, tmux session and the LaunchAgent
start it by that path.

Why: on 2026-11-24 at 17:37 the load was 140 to 210 while the CPU used about 300 %. fseventsd held 9.1 GB and 35 % CPU,
and swap was 59 of 60 GB. Every cargo write in the work folders went through it; `.noindex` keeps out only Spotlight.
A volume's `no_log` is Apple's own switch for that. The maintainer, 2026-11-24, on building it at once: "tools item can
get starved gotta do it now".

Trade-off: a sparse image does not give space back while it is mounted, so it grows to its peak use. Each attach
compacts it first.

Then (2026-12-01): a look of target-sweep net compacts the disk at 50 GB of waste, as an attach does. New builds wait
for it, an hour at most, and the free disk does not gate it.

Then (2026-12-01, later). A net look over 50 GB of waste leaves a line in queue.log. A skip says why, at most once
an hour. A wait for a build says so once. A net that fails shows in Errors until a clean net.

The cause of the silent 18:42 look. On a full main disk, `statvfs` counted the whole image as used. So 199 GB of waste
read 0. The waste now reads the volume's own used space.
