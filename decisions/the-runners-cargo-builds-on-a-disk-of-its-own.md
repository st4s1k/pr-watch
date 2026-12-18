---
name: the-runners-cargo-builds-on-a-disk-of-its-own
date: 2026-11-24
section: how-we-build
state: in force
---

# Lanes and hand builds build on one APFS volume of their own, whose fsevents log is off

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

Then (2026-12-04). Plain `hdiutil compact` gave back 0 or 1 GB on a 169 GB image with 61 GB used. Scattered surviving
files pin bands in APFS sparse images. On a 1 GB scratch test with 20 MB live in 20 files, `SPARSE` kept 64 MB and
`SPARSEBUNDLE` kept 115 MB. A sparse bundle also slows `cargo-sweep`, so the disk stays `SPARSE`.

macOS daemons can hold an idle APFS mount, so a plain `hdiutil detach` fails with `Resource busy`. When no runner
holds the disk, `detach` retries with `-force` and the log says so.

`attach` never drops a compact error. `queue.log` writes `compacted` only when at least 10 % of the waste came back or
the image sits within 10 GB of used space. Otherwise it logs how much came back, and Health keeps showing the waste.
After two no-gain compacts in a row, the net deletes the image and builds a fresh one. Rebuilding drops cached cargo
targets, which is safe because no source files live on the builds disk.

Then (2026-12-17, the dev chat added it). The net deleted every idle target of every disk when one disk ran low: on 12-17 a low builds disk took the main-disk targets of agents at work, and their next builds started from zero (load 90 to 150). Now a low disk makes only the targets on that disk candidates, oldest first. The free space is read again after each delete, and the net stops at a goal above the limit (builds disk 20 GB, main disk 40 GB). The newest full target of each disk stays, the idle 24 h rule included. A hand build's folder in `state/hand-builds.json` is held like a lane's folder, also between two cargo calls.

Then (2026-12-17, the dev chat added it). A ship that waits for the cloud kept its folder through its own cwd and command line and through the hand hold, so at 14:15 about 80 GB of hand targets could not go though nothing built in them. Under 30 GB free on the main disk the net now counts a `prw-dev run ship` and the shells above it as no use of the folder, and takes it oldest first up to the goal. Its `dev/board-window/target/release` stays so a red ship starts again, and a cargo, rustc or test program in the folder still keeps it.

Then (2026-12-18). An empty target folder starts warm as an APFS clone of the newest idle target on the same volume. The seed must match the current rustc, and `cp -c -R -p` keeps its modification times. The builds disk seeds before `target-sweep stamp`, in `BuildsDisk::aim`, and when a runner agent session starts. Hand builds seed in `prw-dev run plan` from another hand worktree or the main checkout. Each clone writes to a temp name beside the target, drops `sweep.timestamp`, and renames when whole. When `target-sweep` deletes a target, it reports no more GB freed than the disk's free space rose.

Then (2026-12-18, later). The builds disk becomes a real APFS volume, `prw-work`, in place of the sparse image. It sits in the Mac's
own container, with an upper limit (quota) of 150 GB. The maintainer made it with
`diskutil apfs addVolume disk3 APFS prw-work -quota 150g`; macOS mounts it at `/Volumes/prw-work` by itself, with no
attach step. Lanes and hand builds both build there, each in its work folder's own `target`, so a warm clone always
stays inside one volume. The compact, its waste count, its wait and the stuck-image steps go with the image.

Then (2026-12-18, later still, a chat build added it). The volume shares the Mac's container with the main disk, so a
delete on it raises the main disk's free space too. A target counts as on the volume by its real path, so the work
link no longer hides it. The main disk's free space is read at the main checkout, never at the work folder (that now
reads the volume). A low volume (free space is the smaller of its quota left and the container's) still takes only
volume targets. A low main disk takes the volume's targets too, oldest first across both, up to the main disk's goal.
The newest full target of each place and the holds stay.

Why: an image gives no space back while it is mounted. From 12-14 to 12-17 builds waited 525 minutes for its compact,
and two compacts gave back nothing. Writes of many small files were 3 to 4 times slower than on a volume. Hand builds
stayed on the main disk and took it down to 12 GB free on 12-17.

Trade-off: one more disk shows in Finder, and FileVault does not cover it. It holds only pr-watch's own build files, and
this repo is public.

Was: The runners' cargo builds on a disk of its own, whose fsevents log is off.
