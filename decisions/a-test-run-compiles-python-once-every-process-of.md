---
name: a-test-run-compiles-python-once-every-process-of
date: 2026-10-06
section: how-we-build
state: in force
---

# A test run compiles Python once: every process of the run reads one bytecode cache.

tests/run.sh compiles the
standard library and bin/, dashboard/ and tests/ into a folder of the run (`tests/bytecode.py`, PYTHONPYCACHEPREFIX).
The sandboxes and the fake launchd pass it on, and nothing writes into it afterwards. The fake gh's and the fake
tmux's code are modules (tests/fake-gh/fakegh.py, faketmux.py) that their commands start with -S. They import only
what a call uses. A part holds 6 tests, 12 for a class with its own setUpClass (it runs once per part). A part's
Chrome is killed at its end. "== budget" says the tests' minutes, never held.
Why: the maintainer: "man tests take long...", then "yeah but 44 min for the full suite? even our services run under
15 min". Apple's python3 keeps its cache in HOME and each sandbox has a fresh one. So every process (each fake gh
call, each watcher cycle) compiled again all it imported. A fake gh call took 145 ms (54 with the cache), a background
review test 7.5 s (3.0).
