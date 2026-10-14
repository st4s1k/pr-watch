// The board names its session: /rename pr-watch-devboard a second after the start, the next free name when another live
// session carries it, nothing when the session keeps its own name or the board does not run there.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { freeName, nameFor } from '../hooks/sessionname.ts'
import { CLONE, ME, WS, start, stubs } from './kit.tsx'

const own = (name: string, nameSource = 'derived') => ({ pid: 100, sessionId: ME, name, nameSource })
const other = (pid: number, name: string) => ({ pid, sessionId: 's' + pid, name, nameSource: 'user' })

test('the first name no other session carries', () => {
  expect(freeName([])).toBe('pr-watch-devboard')
  expect(freeName(['pr-watch-devboard'])).toBe('pr-watch-devboard-2')
  expect(freeName(['pr-watch-devboard', 'pr-watch-devboard-2', 'API-013'])).toBe('pr-watch-devboard-3')
  expect(freeName(['pr-watch-devboard-2'])).toBe('pr-watch-devboard')
})

test('a session keeps one of our names or a name given by hand', () => {
  expect(nameFor(own('pr-watch-89'), [])).toBe('pr-watch-devboard')
  expect(nameFor(undefined, [other(2, 'pr-watch-devboard')])).toBe('pr-watch-devboard-2')
  expect(nameFor(own('pr-watch-devboard-2', 'user'), [])).toBe('')
  expect(nameFor(own('pr-watch-devboard'), [])).toBe('')
  expect(nameFor(own('release-fix', 'user'), [])).toBe('')
  expect(nameFor(own('pr-watch-devboards'), [])).toBe('pr-watch-devboard')
  expect(nameFor(own('pr-watch-dev'), [])).toBe('pr-watch-devboard')                // the old name, given by the board: renamed
})

test('a second after the start, /rename pr-watch-devboard', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'API-013')] })
  await start($)
  expect(calls.renamed).toEqual([])
  await clock.advance(1000)
  expect(calls.renamed).toEqual(['pr-watch-devboard'])
})

test('a second session there becomes pr-watch-devboard-2; a record whose process ended takes no name', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'pr-watch-devboard'), other(3, 'pr-watch-devboard-2')], gone: [3] })
  await start($, CLONE + '/dev')
  await clock.advance(1000)
  expect(calls.renamed).toEqual(['pr-watch-devboard-2'])
})

test('already named (a reload, a resume): no rename', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-devboard'), other(2, 'API-013')] })
  await start($)
  await clock.advance(1000)
  expect(calls.renamed).toEqual([])
})

test('a service repo: no rename', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('service-orders-4f')] })
  await start($, WS + '/service-orders')
  await clock.advance(1000)
  expect(calls.renamed).toEqual([])
})

test('a session nobody is at (claude -p): no rename', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89')] })
  await start($, CLONE, false)
  await clock.advance(1000)
  expect(calls.renamed).toEqual([])
})

test('no session records: nothing renamed, the board still starts', async ($, on) => {
  const { calls, clock } = stubs(on, [])
  await start($)
  await clock.advance(1000)
  expect(calls.renamed).toEqual([])
  expect(calls.registered).toContain('devboard')
})
