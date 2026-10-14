// /devboard names its session pr-watch-dev, so messages from other sessions find the board; the start names nothing
// (the maintainer, 2026-10-15: "why is devboard running automatically in this repo?"; then, the board back in the dev
// session: "gotta move back to naming the session for the devboard pr-watch-dev"). When another live session has the
// name, the pane asks in place of the board, no pr-watch-dev-2 ("I want a message saying that a devboard is already
// running, want to stop that session and restart here?")
import { expect, type Engine } from 'claude-code/testing'
import { test } from './test.ts'
import { holderOf, takesName } from '../hooks/sessionname.ts'
import { takeOverText } from '../hooks/components/TakeOver.tsx'
import { has, pane, start, stubs, WS } from './kit.tsx'

const own = (name: string, nameSource = 'derived') => ({ pid: 100, sessionId: 'this-session', name, nameSource })
const other = (pid: number, name: string) => ({ pid, sessionId: 's' + pid, name, nameSource: 'user', cwd: WS + '/pr-watch' })
const QUESTION = /^A dev board already runs in another session/

const devboard = async ($: Engine, args = '') => {
  await $.command.run({ command: 'devboard', args } as never)
  return $.ui.mount({ ...pane(100), surface: 'terminal' } as never)
}

test('the session takes the name unless it has it or carries one given by hand', () => {
  expect(takesName(undefined)).toBe(true)
  expect(takesName(own('pr-watch-89'))).toBe(true)
  expect(takesName(own('pr-watch-devboard', 'user'))).toBe(true)                // the split's name, given by the board
  expect(takesName(own('pr-watch-devboard-2', 'user'))).toBe(true)              // the split's second board's
  expect(takesName(own('pr-watch-dev-2', 'user'))).toBe(true)                   // an old second board's
  expect(takesName(own('pr-watch-dev', 'user'))).toBe(false)
  expect(takesName(own('pr-watch-dev-x', 'user'))).toBe(false)                  // given by hand
  expect(takesName(own('release-fix', 'user'))).toBe(false)
})

test('the question names the session by its pid and folder, ~ for the home folder', () => {
  expect(takeOverText(other(2, 'pr-watch-dev'), '/Users/dev')).toBe(
    'A dev board already runs in another session (pid 2, in ~/code/pr-watch). Stop that session and run the board here?')
  expect(takeOverText({ pid: 7, cwd: '/opt/pr-watch' }, '/Users/dev')).toBe(
    'A dev board already runs in another session (pid 7, in /opt/pr-watch). Stop that session and run the board here?')
  expect(takeOverText({ pid: 7 }, '/Users/dev')).toBe('A dev board already runs in another session (pid 7). Stop that session and run the board here?')
})

test('the session that holds the name: only pr-watch-dev itself', () => {
  expect(holderOf([other(2, 'pr-watch-dev-2'), other(3, 'pr-watch-devboard')])).toBeUndefined()
  expect(holderOf([other(2, 'API-013'), other(3, 'pr-watch-dev')])?.pid).toBe(3)
})

test('the start names nothing', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'API-013')] })
  await start($)
  await clock.advance(2000)
  expect(calls.renamed).toEqual([])
  expect(calls.registered).toContain('devboard')
})

test('/devboard: /rename pr-watch-dev and the board', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'API-013')] })
  await start($)
  const ui = await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual(['pr-watch-dev'])
  await has(ui, 'pr-watch dev')
  expect(await ui.find({ key: 'takeover-yes' })).toBeUndefined()
})

test('another session has the name: the pane asks, nothing renamed, nothing stopped', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev')] })
  await start($)
  const ui = await devboard($)
  await clock.advance(10)
  await has(ui, QUESTION)
  expect(await ui.find({ key: 'takeover-yes' })).toBeDefined()
  expect(await ui.find({ key: 'takeover-no' })).toBeDefined()
  expect(calls.renamed).toEqual([])
  expect(calls.runs.filter((r) => r[0] === '/bin/kill')).toEqual([])
})

test('Yes: that session is stopped, this one takes the name and shows the board', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev')] })
  await start($)
  const ui = await devboard($)
  await ui.press({ key: 'takeover-yes' })
  await clock.advance(10)
  expect(calls.runs.filter((r) => r[0] === '/bin/kill')).toEqual([['/bin/kill', '2']])
  expect(calls.renamed).toEqual(['pr-watch-dev'])
  await ui.redraw({ ...pane(100).props } as never)
  expect(await ui.find({ type: 'Text', text: QUESTION })).toBeUndefined()
  await has(ui, 'pr-watch dev')
})

test('Yes after that session ended by itself: nothing to stop, the name taken', async ($, on) => {
  const gone: number[] = []
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev')], gone })
  await start($)
  const ui = await devboard($)
  gone.push(2)
  await ui.press({ key: 'takeover-yes' })
  await clock.advance(10)
  expect(calls.runs.filter((r) => r[0] === '/bin/kill')).toEqual([])
  expect(calls.renamed).toEqual(['pr-watch-dev'])
})

test('No: the pane closes, nothing renamed, nothing stopped', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev')] })
  await start($)
  const ui = await devboard($)
  await ui.press({ key: 'takeover-no' })
  await clock.advance(10)
  expect(calls.closed).toEqual(['devboard'])
  expect(calls.renamed).toEqual([])
  expect(calls.runs.filter((r) => r[0] === '/bin/kill')).toEqual([])
})

test('a record whose process ended holds nothing: no question', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev')], gone: [2] })
  await start($)
  const ui = await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual(['pr-watch-dev'])
  expect(await ui.find({ key: 'takeover-yes' })).toBeUndefined()
})

test('a session named by hand keeps its name and shows the board: no question', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('release-fix', 'user'), other(2, 'pr-watch-dev')] })
  await start($)
  const ui = await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual([])
  expect(await ui.find({ key: 'takeover-yes' })).toBeUndefined()
})

test('already pr-watch-dev (a reload, a resume): nothing renamed', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-dev', 'user'), other(2, 'API-013')] })
  await start($)
  await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual([])
})

test('no session records: nothing renamed, the board opens', async ($, on) => {
  const { calls, clock } = stubs(on, [])
  await start($)
  const ui = await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual([])
  await has(ui, 'pr-watch dev')
})
