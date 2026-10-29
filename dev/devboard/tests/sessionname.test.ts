// /devboard names its session pr-watch-dev, so messages from other sessions find the board; the start names nothing
// (the maintainer, 2026-10-15: "why is devboard running automatically in this repo?"; then, the board back in the dev
// session: "gotta move back to naming the session for the devboard pr-watch-dev"). When another live session has the
// name, /devboard asks, no pr-watch-dev-2 ("I want a message saying that a devboard is already running, want to stop
// that session and restart here?"): Yes stops it and opens the window, No opens nothing.
import { expect, type Engine } from 'claude-code/testing'
import { test } from './test.ts'
import { holderOf, takeOverText, takesName } from '../hooks/sessionname.ts'
import { start, stubs, WS } from './kit.ts'

const own = (name: string, nameSource = 'derived') => ({ pid: 100, sessionId: 'this-session', name, nameSource })
const other = (pid: number, name: string) => ({ pid, sessionId: 's' + pid, name, nameSource: 'user', cwd: WS + '/pr-watch' })
const YES = 'Stop it and run the board here'
const kills = (runs: string[][]) => runs.filter((r) => r[0] === '/bin/kill')
const opens = (runs: string[][]) => runs.filter((r) => r[2] === 'board-window').length

const devboard = ($: Engine) => $.command.run({ command: 'devboard', args: '' } as never)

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
  const { calls, clock } = stubs(on, { sessions: [own('pr-watch-89'), other(2, 'API-013')] })
  await start($)
  await clock.advance(2000)
  expect(calls.renamed).toEqual([])
  expect(calls.registered).toContain('devboard')
})

test('/devboard: /rename pr-watch-dev and the window', async ($, on) => {
  const { calls, clock } = stubs(on, { sessions: [own('pr-watch-89'), other(2, 'API-013')] })
  await start($)
  await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual(['pr-watch-dev'])
  expect(opens(calls.runs)).toBe(1)
  expect(calls.asked).toEqual([])
})

test('another session has the name: it asks; Yes stops that session, takes the name and opens the window', async ($, on) => {
  const { calls, clock } = stubs(on, { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev')], ask: YES })
  await start($)
  await devboard($)
  await clock.advance(10)
  expect(calls.asked).toHaveLength(1)
  expect(kills(calls.runs)).toEqual([['/bin/kill', '2']])
  expect(calls.renamed).toEqual(['pr-watch-dev'])
  expect(opens(calls.runs)).toBe(1)
})

test('No: nothing renamed, nothing stopped, no window', async ($, on) => {
  const { calls, clock } = stubs(on, { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev')], ask: 'Leave it' })
  await start($)
  await devboard($)
  await clock.advance(10)
  expect(calls.asked).toHaveLength(1)
  expect(calls.renamed).toEqual([])
  expect(kills(calls.runs)).toEqual([])
  expect(opens(calls.runs)).toBe(0)
})

test('a record whose process ended holds nothing: no question', async ($, on) => {
  const { calls, clock } = stubs(on, { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev')], gone: [2] })
  await start($)
  await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual(['pr-watch-dev'])
  expect(calls.asked).toEqual([])
})

test('a session named by hand keeps its name and opens the window: no question', async ($, on) => {
  const { calls, clock } = stubs(on, { sessions: [own('release-fix', 'user'), other(2, 'pr-watch-dev')] })
  await start($)
  await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual([])
  expect(calls.asked).toEqual([])
  expect(opens(calls.runs)).toBe(1)
})

test('already pr-watch-dev (a reload, a resume): nothing renamed', async ($, on) => {
  const { calls, clock } = stubs(on, { sessions: [own('pr-watch-dev', 'user'), other(2, 'API-013')] })
  await start($)
  await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual([])
})

test('no session records: nothing renamed, the window opens', async ($, on) => {
  const { calls, clock } = stubs(on)
  await start($)
  await devboard($)
  await clock.advance(10)
  expect(calls.renamed).toEqual([])
  expect(opens(calls.runs)).toBe(1)
})
