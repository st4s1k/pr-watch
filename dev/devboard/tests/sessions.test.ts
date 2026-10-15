// The Sessions card opens, lists, ends and names every session (the maintainer, 2026-10-15: "I wanna be able to hover
// and open on these as well", "expand that and see all session, inspect them, end them if eneded, or ask you to end
// them, clean-up", then "Yes, build it"): your sessions' names open them in a Ghostty window, a blue › line lists the
// other Claude sessions on this Mac, End on each asks first, Clean up ends the idle ones whose name was not given by
// hand. The pid is ended by runner/endsession.py, which checks it is still that session (tests/test_endsession.py)
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, OtherSession } from '../hooks/model.ts'
import { cleanable } from '../hooks/cleanup.ts'
import { cleanQuestion, endOtherQuestion } from '../hooks/prompts.ts'
import { RUNNING } from './fixtures.ts'
import { board, clickTitle, fits, has, ME, opened, said, stubs, TOOLS } from './kit.tsx'
import { tooLong } from './sentences.ts'

const yours = (name: string, state: string, pid: string, extra: Partial<OtherSession> = {}): OtherSession =>
  ({ name, folder: '~/code/pr-watch', state, pid, sid: 's' + pid, minutes: 130, ...extra })
const OTHER = [
  yours('pr-watch-64', 'busy', '5181', { minutes: 3 }),
  yours('Fix the flaky tests in the gate', 'idle', '5182'),                           // its name made up: its first request
  yours('release-notes', 'idle', '5183', { byHand: true }),                           // named by hand
  yours('pr-watch-dev', 'idle', '5184', { byHand: true }),                            // the board's own
  yours('pr-watch-e1', 'idle', '5185', { sid: ME }),                                  // this session
]
const AWAY = [{ name: 'review ABC-20', folder: '~/w/service-orders', state: 'idle', pid: '7001', sid: 's7001', minutes: 45 },
  { name: 'channel', folder: '~/w/notes', state: 'busy', pid: '7002', sid: 's7002', minutes: 5 }]
const MANY: BoardData = { ...RUNNING, sessions: { runner: RUNNING.sessions!.runner, other: OTHER, elsewhere: 2, away: AWAY } }

const opens = (runs: string[][]) => runs.filter((argv) => argv[0] === '/usr/bin/osascript').map((argv) => argv[2])
const ends = (runs: string[][]) => runs.filter((argv) => String(argv[1]).endsWith('/endsession.py'))
const follow = (pid: string, label: string) =>
  'tell application "Ghostty" to new window with configuration {command:"/usr/bin/python3 ' + TOOLS + '/runner/follow.py ' + pid + " '" + label + "'\"}"

test('each of your sessions lights under the pointer and opens in a Ghostty window, as a runner\'s does', async ($, on) => {
  const { calls } = stubs(on, [MANY])
  const ui = await opened($, 140)
  await clickTitle(ui, 'sessions')
  expect((await ui.find({ type: 'Button', key: 'open-o-5182' }))?.props).toMatchObject({ label: 'Fix the flaky tests in the gate', plain: true })
  await ui.press({ key: 'open-o-5181' })
  expect(opens(calls.runs)).toEqual([follow('5181', 'pr-watch-64')])
  expect(calls.toasts).toEqual([])
})

test('the other sessions on this Mac: a blue › line that opens them, listed the same way, with End', async ($, on) => {
  const { calls } = stubs(on, [MANY])
  const ui = await opened($, 140)
  await clickTitle(ui, 'sessions')
  await has(ui, '›')
  expect((await ui.find({ type: 'Button', key: 'away' }))?.props).toMatchObject({ label: '2 other Claude sessions on this Mac', plain: true })
  expect(await ui.find({ key: 'open-o-7001' })).toBeUndefined()
  await ui.press({ key: 'away' })
  await has(ui, '▾')
  expect((await ui.find({ type: 'Button', key: 'open-o-7001' }))?.props.label).toBe('review ABC-20')
  await has(ui, '  ~/w/service-orders')
  await has(ui, 'idle · 45 min')
  expect(await ui.find({ type: 'Button', key: 'end-o-7002' })).toBeDefined()
  await ui.press({ key: 'open-o-7001' })
  expect(opens(calls.runs)).toEqual([follow('7001', 'review ABC-20')])
  await ui.press({ key: 'away' })
  expect(await ui.find({ key: 'open-o-7001' })).toBeUndefined()                        // pressed again: folded
})

test('End on your session asks first; Keep it running ends nothing', async ($, on) => {
  const { calls } = stubs(on, [MANY], { ask: 'Keep it running' })
  const ui = await opened($, 140)
  await clickTitle(ui, 'sessions')
  await ui.press({ key: 'end-o-5181' })
  expect(calls.asked).toEqual(['End the session pr-watch-64 (pid 5181, ~/code/pr-watch, busy, 3 min in)? Its transcript stays: claude --resume opens it again.'])
  expect(ends(calls.runs)).toEqual([])
})

test('End it ends that pid through endsession.py with its session id, which ends it only while it is still that session', async ($, on) => {
  const { calls } = stubs(on, [MANY], { ask: 'End it', ends: 'ended 7001\n' })
  const ui = await opened($, 140)
  await clickTitle(ui, 'sessions')
  await ui.press({ key: 'away' })
  await ui.press({ key: 'end-o-7001' })
  expect(ends(calls.runs)).toEqual([['/usr/bin/python3', TOOLS + '/runner/endsession.py', '7001', 's7001']])
  expect(calls.toasts).toEqual(['Ended 1 session.'])
})

test('End on a session no longer that one: endsession.py leaves it alone and the toast says so', async ($, on) => {
  const { calls } = stubs(on, [MANY], { ask: 'End it', ends: 'gone 5181\n' })
  const ui = await opened($, 140)
  await clickTitle(ui, 'sessions')
  await ui.press({ key: 'end-o-5181' })
  expect(calls.runs.some((argv) => argv[0] === '/bin/kill')).toBe(false)
  expect(calls.toasts).toEqual(['1 was no longer the session shown: left alone.'])
})

test('End on this session itself asks nothing and ends nothing', async ($, on) => {
  const { calls } = stubs(on, [MANY], { ask: 'End it' })
  const ui = await opened($, 140)
  await clickTitle(ui, 'sessions')
  await ui.press({ key: 'end-o-5185' })
  expect([calls.asked, ends(calls.runs), calls.toasts]).toEqual([[], [], ['That is this session, the board\'s own.']])
})

test('Clean up lists only the idle sessions whose name was made up, never a busy one, one named by hand or this one', async ($, on) => {
  expect(cleanable(MANY.sessions, ME).map((o) => o.pid)).toEqual(['5182'])
  expect(cleanable({ runner: [], other: [yours('pr-watch-dev', 'idle', '9')] })).toEqual([])   // the board's name, whoever gave it
  const { calls } = stubs(on, [MANY], { ask: 'End them', ends: 'ended 5182\n' })
  const ui = await opened($, 140)
  await clickTitle(ui, 'sessions')
  await ui.press({ key: 'cleanup' })
  expect(calls.asked).toEqual(['End 1 idle session whose name Claude Code made up? Its transcript stays.\n  Fix the flaky tests in the gate · ~/code/pr-watch · idle 2 h'])
  expect(ends(calls.runs)).toEqual([['/usr/bin/python3', TOOLS + '/runner/endsession.py', '5182', 's5182']])
  expect(calls.toasts).toEqual(['Ended 1 session.'])
})

test('Clean up: Keep them ends nothing; with nothing to clean up the title has no Clean up', async ($, on) => {
  const { calls } = stubs(on, [MANY], { ask: 'Keep them' })
  const ui = await opened($, 140)
  await ui.press({ key: 'cleanup' })
  expect(ends(calls.runs)).toEqual([])
  expect(said(board(RUNNING, 140)).includes('Clean up')).toBe(false)
})

test('every line fits from 60 to 140 columns, the other sessions open; the questions keep their sentences short', () => {
  for (const cols of [60, 80, 110, 140]) fits(board(MANY, cols, { sessions: true, away: true }), cols)
  for (const o of [...OTHER, ...AWAY]) expect(tooLong(endOtherQuestion(o))).toEqual([])
  expect(tooLong(cleanQuestion(OTHER))).toEqual([])
})
