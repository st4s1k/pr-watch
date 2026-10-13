# The tests that fail only when the Mac is busy pass every time

The maintainer (2026-10-03) agreed to fix them. From queue.log since 2026-10-01 (39 suite runs needed a rerun, each
~10 min): test_pages.Pages 29, test_update.ReleaseNotes 11, test_phone.Phone 11, test_pages.Pictures 7,
test_sessions.ReviewLevels 5, test_sessions.Background 5, test_app.Unbuilt 5, test_sessions.NoSecondEntry 2,
test_server.Wizard 2, test_server.Health 2. Each passed alone.

Build: for each class, find what depends on speed (fixed sleeps, a page read before its data or its render, a server
not yet listening, a timeout tuned for an idle Mac, two tests sharing a port or a file) and make it wait for the
condition itself (page.wait on a state, the server's ready line, the injectable clock), with timeouts that hold under
`TEST_JOBS=6` on a busy Mac; no sleep added. Prove it: run each fixed class 10 times under load (the full suite at
TEST_JOBS=6 running alongside) with no failure, and say the counts in the commit. Also: the runner's rerun step logs
which test failed (its name and the first assertion line), so a future flake is named, not just its class.
