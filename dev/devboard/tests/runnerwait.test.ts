// What an In flight card says with nothing in flight (hooks/runnerwait.ts): what its runner waits for in place of
// "Nothing builds or ships now.": the ship lock, stopped and why, a pause by you or by the health check, the usage
// gate; the line kept only when it has nothing to do. The bug runner's card says its lock waits the same way. And the
// reader's lock wait (reader/lockwait.ts): the runner's last line, as runner/ts/hold.ts says it. The tools' card says
// in one line why their runner builds nothing.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { buildWait, toolsWait } from '../hooks/runnerwait.ts'
import { lockWait } from '../hooks/reader/lockwait.ts'
import { BUGS_IDLE, BUGS_STOPPED, GATED, LOCK, LOCK_WAITS, RUNNING, TOOLS_HELD } from './fixtures.ts'
import { board, find, must, said } from './kit.tsx'

const IDLE: BoardData = { ...RUNNING, flight: null }
const runner = (more: Partial<BoardData['runner']>): BoardData => ({ ...IDLE, runner: { ...IDLE.runner, ...more } })
const words = (d: BoardData) => buildWait(d).map((s) => [...s.segs, ...(s.end || [])].map((x) => ('t' in x ? x.t : '')).join(''))

test("nothing to wait for: today's line, over the last release", () => {
  expect(words(IDLE)).toEqual(['Nothing builds or ships now.'])
  const card = must(board(IDLE, 80), 'flight')
  expect([said(must(card, 'f-none')), find(card, 'f-lock')]).toEqual(['Nothing builds or ships now.', undefined])
})

test('the ship lock: whose step it waits for, since when, and what it does then, in place of the line', () => {
  const card = must(board(LOCK_WAITS, 80), 'flight')
  expect([said(must(card, 'f-lock')), said(must(card, 'f-lock-then'))])
    .toEqual(["Waits for the bug runner's release v1.154.3.", 'Since 13:25. Then it pushes the queue change.'])
  expect(find(card, 'f-none')).toBeUndefined()
  expect(said(must(card, 'f-last'))).toContain('Last release v1.72.3')
})

test('each wait in its own words', () => {
  const STOP = { item: 'An item.', why: 'the build session did not finish', said: '', time: '00:37' }
  expect([
    words(runner({ running: false, stopped: STOP })),
    words({ ...runner({ running: false }), stop: { how: 'now', since: '18:02', waits: '', ended: '18:03' } }),
    words(runner({ running: false })),
    words({ ...IDLE, pause: { by: 'you', since: '17:42', waiting_for: [] } }),
    words({ ...IDLE, pause: { by: 'network', since: '17:40', waiting_for: ['GitHub'] } }),
    words({ ...GATED, flight: null }),
    words({ ...IDLE, lane_pauses: { queue: '20:30' } }),                 // its own Pause line says it already
  ]).toEqual([
    ['Stopped at 00:37: the build session did not finish.'],
    ['Stopped by you.'],
    ['Not running.'],
    ['Paused by you.', 'No build starts until Resume.'],
    ['Paused: no network.', 'It goes on by itself when the health check is green.'],
    ['Paused by the usage gate · room about Tue 14:00', 'Looks again 11:02.'],
    [],
  ])
})

test('each line whole on a card 60 columns wide, the longest holder too', () => {
  const doctor = { holder: "a doctor's push and release of abc1234", then: 'pushes the park of def5678', since: '13:25' }
  const waits = [{ ...IDLE, pause: { by: 'network', since: '17:40', waiting_for: [] } }, { ...GATED, flight: null },
    { ...LOCK_WAITS, runner: { ...LOCK_WAITS.runner, waits: doctor } }]
  for (const d of waits) {
    const card = must(board(d, 60), 'flight')
    for (const s of buildWait(d)) expect(said(must(card, 'f-' + s.key))).not.toContain('…')
  }
})

test('the lock wait comes before a pause; a runner that stopped while it waited says why it stopped', () => {
  expect(words({ ...LOCK_WAITS, pause: { by: 'you', since: '17:42', waiting_for: [] } })[0]).toMatch(/^Waits for the bug /)
  expect(words({ ...LOCK_WAITS, lane_pauses: { queue: '20:30' } })[0]).toMatch(/^Waits for the bug /)
  expect(words({ ...LOCK_WAITS, runner: { ...LOCK_WAITS.runner, running: false, stopped: { why: 'killed', time: '13:40' } } }))
    .toEqual(['Stopped at 13:40: killed.'])
})

test("the bug runner's card says its lock wait the same way; stopped, it says only its stop", () => {
  const card = must(board(LOCK_WAITS, 140), 'bug-flight')
  expect([said(must(card, 'bf-lock')), said(must(card, 'bf-lock-then'))])
    .toEqual(["Waits for the runner's queue change.", 'Since 13:25. Then it pushes the queue change.'])
  expect([find(card, 'bf-none'), find(card, 'bf-wait')]).toEqual([undefined, undefined])
  const stopped = must(board({ ...RUNNING, bugs: { ...BUGS_STOPPED, runner: { ...BUGS_STOPPED.runner, waits: LOCK } } }, 140), 'bug-flight')
  expect(find(stopped, 'bf-lock')).toBeUndefined()
  expect(find(must(board({ ...RUNNING, bugs: BUGS_IDLE }, 140), 'bug-flight'), 'bf-wait')).toBeDefined()   // no wait: as before
})

// The tools runner in `state`, nothing in flight
const toolsIn = (more: Partial<NonNullable<NonNullable<BoardData['tools']>['runner']>>): BoardData =>
  ({ ...RUNNING, tools: { ...TOOLS_HELD, flight: null, runner: { running: true, state: 'running', ...more } } })
const toolsWords = (d: BoardData) => toolsWait(d).map((s) => [...s.segs, ...(s.end || [])].map((x) => ('t' in x ? x.t : '')).join(''))

test("the tools' card, nothing in flight: why their runner builds nothing, in one line", () => {
  const gated = toolsIn({ state: 'paused', paused: { until: '06:59', next_look: '03:55' } })
  const card = must(board(gated, 80, { tools: true }), 'tools-flight')
  expect(said(must(card, 'tf-gate'))).toBe('Paused by the usage gate · room about 06:59')
  expect(said(must(card, 'tf-gate-look'))).toBe('Looks again 03:55.')
  expect(find(card, 'tf-none')).toBeUndefined()
  expect(said(must(board(gated, 40, { tools: true }), 'tf-gate'))).toMatch(/… · room about 06:59$/)   // narrow: its time whole
  expect([
    toolsWords(toolsIn({ state: 'paused', paused: { until: '', next_look: '03:55' } })),
    toolsWords(toolsIn({ running: false, state: 'stopped', stopped: { item: '', why: 'no worktree', said: '', time: '02:10' } })),
    toolsWords(toolsIn({ running: false, state: 'off' })),
    toolsWords(toolsIn({ state: 'waiting' })),
    toolsWords(toolsIn({ state: 'stopping' })),
    toolsWords(toolsIn({ state: 'running' })),
    toolsWords({ ...RUNNING, tools: { ...TOOLS_HELD, flight: null } }),               // no runner read: as before
    toolsWords({ ...toolsIn({ state: 'paused' }), lane_pauses: { tools: '21:05' } }),  // its own Pause line says it already
  ]).toEqual([
    ['Paused by the usage gate', 'Looks again 03:55.'],
    ['Tools runner stopped at 02:10: no worktree'],
    ['Tools runner not running'],
    ['Tools runner waiting for an item'],
    ['Tools runner stops after this item'],
    ['Nothing builds now.'],
    ['Nothing builds now.'],
    [],
  ])
})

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

test('the usage gate in the same words on all three cards (the maintainer, 2026-10-20: "same wording on all three cards")', () => {
  const gate = { until: '12:43', next_look: '12:44' }
  const d: BoardData = { ...runner({ paused: gate }), bugs: { ...BUGS_IDLE, runner: { ...BUGS_IDLE.runner, state: 'paused', paused: gate } },
    tools: { ...TOOLS_HELD, flight: null, runner: { running: true, state: 'paused', paused: gate } } }
  const cards = board(d, 140, { tools: true })
  const lines = (card: string, k: string) => [said(must(must(cards, card), k + '-gate')), said(must(must(cards, card), k + '-gate-look'))]
  const want = ['Paused by the usage gate · room about 12:43', 'Looks again 12:44.']
  expect([lines('flight', 'f'), lines('bug-flight', 'bf'), lines('tools-flight', 'tf')]).toEqual([want, want, want])
})
