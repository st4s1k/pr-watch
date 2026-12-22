---
name: a-test-class-whose-tests-only-read-shares-one
date: 2026-10-13
section: how-we-build
state: retired
---

# (Retired 2026-12-22) A test class whose tests only read shares one sandbox and one dashboard; a test that writes gets its own.

A
`ReadOnly` class (tests/readonly.py) makes its sandbox and starts its dashboard once in setUpClass. tests/parallel.py
runs it as one part, so once per class, started before the other parts so it never ends the run last. Each test still
opens its own page (a browser context). After each test, its pages closed, the sandbox's files must be as they were.
So must the changes the fakes were asked for (the fake GitHub's mutations.log, launchctl, tmux and brew calls that
change something). A test that writes fails, naming what it changed, and moves to a class with a sandbox per test.
What a read writes by itself is no change. That is a lock file, gh's kept answers (gh-etags), a fake's working folder,
and a fake's record of a call that only reads. Cleanup stays per test. A test that writes gets a fresh sandbox,
deleted after it.
Why: on 2026-10-13, the maintainer asked about reusing test setup and delaying cleanup to speed up tests. They approved sharing one server per read-only test class. Cleanup stays per test, as deleting a folder takes milliseconds and leftovers make tests flaky. A shared class's part of 12 tests started its dashboard again for every part (test_components, 8 starts for 87 tests). Its tests could leave a change for the next one unnoticed (test_server.Dashboard, an error acknowledged, the setup's brew install).

Retired (2026-12-22): `tests/readonly.py`, the Python test classes and the dashboard they shared. That no test relies on what another changed stands in "Each type is tested alone: its parts come in through traits, and its test mocks them".
