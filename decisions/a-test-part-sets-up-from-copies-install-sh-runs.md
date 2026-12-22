---
name: a-test-part-sets-up-from-copies-install-sh-runs
date: 2026-10-04
section: how-we-build
state: retired
---

# (Retired 2026-12-22) A test part sets up from copies: install.sh runs once per starting state for the whole run, and a part starts one Chrome with a private window per test.

With `box.install()` (tests/installs.py), the first sandbox that starts a
given way installs. Every later one gets a copy with every path moved to its own folder. A copy that names another
folder, or a link out of its folder and the repo, fails the install. A sandbox with something running in it, a failed
install and one that leaves a job running install for real; test_install installs from scratch. The git repos a test
starts from are made the same way (tests/repocopies.py, test_update's Copies). They are made once per run, packed, and
copied with their paths moved. A copy that names the sandbox that made them fails. Each page is a browser context (its
own cookies, storage and cache, as a new Chrome) and closes with its sandbox. A test still never relies on what an
earlier test changed, and keeps its assertions.
Why: the maintainer asked why fixes and tests ran slowly, and approved this speedup once satisfied it kept product quality intact. Each part ran install.sh (about 6 s) and each page test started a Chrome of its own (about 140). Also, "Chrome did not answer in time" at load 50 to 70 failed the last five full runs on 2026-10-04. On 2026-10-06, they noted the 44 min suite exceeded the 15 min target. test_update made repos for each of its 70 tests in about 2.5 s while a copy takes about 0.3 s.

Retired (2026-12-22): `install.sh`, `tests/installs.py` and the page tests in Chrome. That no test relies on what another changed stands in "Each type is tested alone: its parts come in through traits, and its test mocks them".
