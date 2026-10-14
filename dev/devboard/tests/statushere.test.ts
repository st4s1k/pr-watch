// The status line under the prompt shows only where the board is wanted: while the board is open in the session, or in
// the board's own session (pr-watch-devboard) and the dev session (pr-watch-dev). Any other session in the clone has
// none (the maintainer, 2026-10-15: "so about that devboard info in a terminal without a devboard, what's up with
// that?", then "yes, build it")
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { showsStatus } from '../hooks/sessionname.ts'
import { statusLine } from '../hooks/status.ts'
import { RUNNING } from './fixtures.ts'
import { CLOSER, closeBoard, opened, start, stubs } from './kit.tsx'

const LINE = statusLine(RUNNING)
const own = (name: string, nameSource = 'derived') => ({ pid: 100, sessionId: 'this-session', name, nameSource })

test('the line shows in pr-watch-devboard and pr-watch-dev only', () => {
  expect(showsStatus('pr-watch-devboard')).toBe(true)
  expect(showsStatus('pr-watch-dev')).toBe(true)
  for (const name of [undefined, '', 'pr-watch-e0', 'pr-watch-devboard-2', 'pr-watch-dev-x', 'release-fix']) {
    expect(showsStatus(name)).toBe(false)
  }
})

test('another session in the clone: no line', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { sessions: [own('pr-watch-e0')] })
  await start($)
  await clock.advance(2000)
  expect(calls.reads).toBeGreaterThan(0)
  expect(calls.status.filter(Boolean)).toEqual([])
})

test('no session record to read: no line', async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING])
  await start($)
  await clock.advance(2000)
  expect(calls.status.filter(Boolean)).toEqual([])
})

for (const name of ['pr-watch-dev', 'pr-watch-devboard']) {
  test(name + ': the line, the board closed', async ($, on) => {
    const { calls, clock } = stubs(on, [RUNNING], { sessions: [own(name, 'user')] })
    await start($)
    await clock.advance(2000)
    expect(calls.status.at(-1)).toBe(LINE)
  })
}

test('a session renamed later: the line from its next read, and gone when renamed again', async ($, on) => {
  const record = own('pr-watch-e0')
  const { calls, clock } = stubs(on, [RUNNING], { sessions: [record], still: true })
  await start($)
  await clock.advance(2000)
  expect(calls.status.filter(Boolean)).toEqual([])
  record.name = 'pr-watch-dev'
  await clock.advance(30000)
  expect(calls.status.at(-1)).toBe(LINE)
  record.name = 'release-fix'
  await clock.advance(30000)
  expect(calls.status.at(-1)).toBe('')
})

test('the board open in a session named otherwise: the line while open, gone when it closes', { plugins: [CLOSER] }, async ($, on) => {
  const { calls, clock } = stubs(on, [RUNNING], { sessions: [own('release-fix', 'user')] })
  await opened($)
  await clock.advance(10)
  expect(calls.status.at(-1)).toBe(LINE)
  await closeBoard($)
  expect(calls.status.at(-1)).toBe('')
})
