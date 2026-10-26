// The feature runner's note on tests in its build prompt (lane app only; bug and tools builds keep theirs): a feature
// ships fully covered by its own tests (the maintainer, 2026-10-26: "need a new rule, that will probably also save us
// some token rate usage, no feature build goes untested (fully)"; "it may be slow to deliver"). covered.ts checks it
// at the ship.
export const FEATURE_TESTS = '\n\nTESTS FOR A FEATURE, overrides steps 3 and 5 on tests, and the "tests may wait" and ' +
  '"write no page test" words (the maintainer, 2026-10-26: "no feature build goes untested (fully)"): your item\'s ' +
  '"What you\'ll see" and "Expected" lines each get a test that fails without your change, written first, run alone ' +
  '(`TEST_JOBS=4 tests/run.sh <module>.<Class>.<test>`), seen failing for the item\'s reason, then passing after the ' +
  'change; a look line gets its component or page test too. Run no full suite and no whole big module: the runner ' +
  'runs the tests of your changed files, then refuses the commit (a fix session follows) when it changes no test file, ' +
  'when a test you changed or added does not run each Python line you changed in bin/ or dashboard/, or when no ' +
  'changed test names a dashboard/ui component you changed by its file name. Only code a test runs in its own process counts (not the dashboard or script a test starts in its sandbox: test those functions directly). A move-out ("Move-out:" in its title) ' +
  'runs the test modules of the code it moves, as before.'
