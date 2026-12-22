---
name: on-github-only-main-keeps-built-dependencies
date: 2026-12-17
section: how-we-build
state: in force
---

# On GitHub only main keeps built dependencies; every other run reads them (2026-12-17).

`.github/workflows/kept-builds.yml` is the only workflow that saves built dependencies, and only on `main`. It runs when the dependencies or the action change, each night, and by hand. It runs no test, so a red test never keeps a build away. Every other run reads the exact name, else the newest older one of its kind. The action `.github/actions/kept-build` is the one owner of the toolchain, the compiler's settings, and the name and folders of the kept builds. The dev chat added this.

Why: GitHub shows a kept build only to the branch that saved it, and those of `main` to all. On 2026-12-17 each branch saved its own 3.3 GB, and `rust.yml` saved 1.8 GB more per run under a name no later run used. The repo may keep 10 GB, so the copies pushed each other out. A check took 4 to 6 minutes on the merge train's branch and 13 to 18 on every other. Windows had no kept build at all, because it was saved only after a green job. One set of all six kinds is 4.1 GB, so an old and a new set fit side by side.

Downside: after a change of the dependencies, checks build the changed ones themselves until `main` has saved the new set. In the first trial that took about 30 minutes.

Then (2026-12-22): there are seven kinds. `windows-lint` has a kept build of its own, because `lint` holds nothing for the Windows target. `linux`, `windows` and `macos` also hold what the tests' set-up builds. The name of a kept build also holds the text of the action, so any edit of that file makes a new set. Sizes of the target folder with only outside crates, measured on a Linux machine, then packed with `gzip -1`: `lint` 833 MB, 308 packed; `linux` 1826 MB, 652 packed; `windows-lint` 666 MB, 236 packed. The other four were not measured. Was: six kinds.
