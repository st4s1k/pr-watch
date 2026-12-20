---
name: the-old-python-app-is-gone-code-rs-block-python
date: 2026-11-06
section: how-we-build
state: in force
---

# The old Python app is gone; `code.rs` block `python_gone` keeps it gone (2026-11-06).

The repo holds no `.py` file outside
`dev/`, no `skills/` folder (the shipped skills are `skills-prw/`) and no Python test.
In `bin/` there are only `build-app.sh` and `release.sh`. The root installers (`install.sh`, `uninstall.sh`, `Install PR Watch.command`) and
`launchd/` went with it, because `prw install` and `prw uninstall` do their work. `bin/release.sh` cuts a release in
bash alone (the version and CHANGELOG checks, the heading, the push, `gh release create`), tested by `updates.rs` block `release_cut`.
It no longer takes the README pictures, whose scripts ran the old dashboard. The page's static rules (tokens for
colours, one way to the server, htm's `${…}`, no system list) are checked in Rust by `pages.rs` block `page_rules`. The dev tools
skip what is gone. A run of the Python tests is a pass with no test (`runner/ts/world.mjs`), and a release's shipped
files are judged in `runner/ts/releasetime.mjs`. Not moved, and left to the maintainer, are the page component and page
tests that drove the old dashboard in Chrome. They cover render budgets, the gallery in every theme, and the guard
ratchets for raw spacing and big files. The README pictures are not moved either. Why: since the switch builds kept changing Python the app no longer ships, and every skill change was written twice. On 2026-11-02, the maintainer approved all three cuts for queuing ("The Python goes").
