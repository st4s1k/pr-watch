// What an In flight card says with nothing in flight (hooks/runnerwait.ts): what its runner waits for in place of
// "Nothing builds or ships now.": the ship lock, stopped and why, a pause by you or by the health check, the usage
// gate; the line kept only when it has nothing to do. The bug runner's card says its lock waits the same way. And the
// reader's lock wait (reader/lockwait.ts): the runner's last line, as runner/ts/hold.ts says it. The tools' card says
// in one line why their runner builds nothing.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { lockWait } from '../hooks/reader/lockwait.ts'
import { BUGS_IDLE, BUGS_STOPPED, GATED, LOCK, LOCK_WAITS, RUNNING, TOOLS_HELD } from './fixtures.ts'
const IDLE: BoardData = { ...RUNNING, flight: null }
const runner = (more: Partial<BoardData['runner']>): BoardData => ({ ...IDLE, runner: { ...IDLE.runner, ...more } })
// The tools runner in `state`, nothing in flight
const toolsIn = (more: Partial<NonNullable<NonNullable<BoardData['tools']>['runner']>>): BoardData =>
  ({ ...RUNNING, tools: { ...TOOLS_HELD, flight: null, runner: { running: true, state: 'running', ...more } } })
const at = (time: string, text: string) => '2026-10-12 ' + time + ' ' + text

test("the reader: the runner waits while its last line is the lock's wait; the watchdog's lines are not its own", () => {
  const wait = at('13:25', "  waits for the bug runner's release v1.154.3, then pushes the queue change")
  expect(lockWait([at('13:24', 'WORK.md: queued An item'), wait])).toEqual(LOCK)
  expect(lockWait([wait, at('13:30', 'watchdog: the bug runner release v1.154.3 failed: a doctor'), at('13:31', 'groom: 1 dropped'),
    at('13:32', 'docs sweep: 1 queued: README.md')])).toEqual(LOCK)
  expect(lockWait([wait, at('13:29', '  pushed the queue change to main: abc1234')])).toBeNull()   // it has the lock
  expect(lockWait([])).toBeNull()
  expect(lockWait([at('13:25', "  waits for a doctor's push and release of abc1234, then pushes def5678 and releases")]))
    .toEqual({ holder: "a doctor's push and release of abc1234", then: 'pushes def5678 and releases', since: '13:25' })
  expect(lockWait([at('13:25', "  a doctor waits for the bug runner's release v1.154.3, then pushes def5678 and releases")]))
    .toBeNull()                                                     // a doctor's wait: no runner's
})
