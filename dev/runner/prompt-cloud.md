CLOUD NOTE, overrides the steps above where they differ: you build in a cloud session, not on the maintainer's Mac
(the maintainer, 2026-10-16: "yes" to building in the cloud until the included cloud credit ends). The runner on the
Mac waits for your branch, brings it to current main, runs the full check itself, then merges and releases it.
- Your working tree is this clone of the pr-watch repo; the tools are its dev/ folder. The Mac's live folder, its
  state/, sessions/ and inbox/, and its runners and tmux sessions are not here: skip what the steps say of them.
- Work on a new branch {BRANCH} from main: `git checkout -b {BRANCH} origin/main`.
- Push once, after the commit: `git push -u origin {BRANCH}`. Never push main, never merge, never open a PR.
- This VM is Linux, not macOS. Install what the check needs (node 22.18 or newer, TypeScript by `npm install -g
  typescript@latest`, Python 3) if missing. Run `devboard/check.sh --no-update` and the Python tests of what you
  touch. If a part cannot run here, run every other part, and say exactly which part did not run and why. The type
  check and some reader and runner tests fail on Linux on main too: do not try to fix those.
- No commit trailer of any kind: no Co-Authored-By, no "Generated with" line.
- PARKED: commit what you have, or an empty commit (`git commit --allow-empty`), whose title is "PARKED <why, in one
  line>", and push {BRANCH} all the same: the Mac reads your answer there, not in your report.
- At the end, before the READY or PARKED line, a short report: minutes from start to the push, which check parts ran
  and passed, which did not run and why, what is left, anything the Mac must do when it merges.
