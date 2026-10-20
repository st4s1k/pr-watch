// The board's tests take `test` from here: the same test, with 90 s to run unless it says its own time. The Mac is
// busy while the runners check a build (a load near 100 on 2026-10-09): a test of 3 s alone took over 5 s there, the
// kit's own limit, and failed a check its item had not broken. The "every line fits" tests take 18 s alone and went
// over 30 s at a load of 120 (2026-10-20). A wait on the mock clock still ends after 10 s of real time: a test that
// needs one keeps the pane still (stubs' still).
import { test as kitTest, type TestRest } from 'claude-code/testing'

export const TEST_MS = 90000

export const test = (name: string, ...rest: TestRest): void => {
  const [options, body] = rest.length === 1 ? [{}, rest[0]] : rest
  kitTest(name, { timeoutMs: TEST_MS, ...options }, body)
}
