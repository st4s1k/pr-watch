# Tests

The failing tests of the tests job, worked by the tests runner (tmux pr-watch-testfix) beside the Queue's, the Bugs' and
the tools' runners. The tests job adds an item for each test that fails in a release and again in its rerun, and for
each flaky one; this runner fixes one at a time, running that test's file and nothing more. Its items live in
`dev/queue/tests/` on the `queue` branch (migrated 2026-10-26).

