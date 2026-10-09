// The board names its session: /rename pr-watch-dev a second after the start, the next free name when another live
// session carries it, nothing when the session keeps its own name or the board does not run there.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { freeName, nameFor } from '../hooks/sessionname.ts'
import { HOME, ME, start, stubs } from './kit.tsx'

const own = (name: string, nameSource = 'derived') => ({ pid: 100, sessionId: ME, name, nameSource })
const other = (pid: number, name: string) => ({ pid, sessionId: 's' + pid, name, nameSource: 'user' })

test('the first name no other session carries', () => {
  expect(freeName([])).toBe('pr-watch-dev')
  expect(freeName(['pr-watch-dev'])).toBe('pr-watch-dev-2')
  expect(freeName(['pr-watch-dev', 'pr-watch-dev-2', 'API-013'])).toBe('pr-watch-dev-3')
  expect(freeName(['pr-watch-dev-2'])).toBe('pr-watch-dev')
})

test('a session keeps one of our names or a name given by hand', () => {
  expect(nameFor(own('pr-watch-89'), [])).toBe('pr-watch-dev')
  expect(nameFor(undefined, [other(2, 'pr-watch-dev')])).toBe('pr-watch-dev-2')
  expect(nameFor(own('pr-watch-dev-2', 'user'), [])).toBe('')
  expect(nameFor(own('pr-watch-dev'), [])).toBe('')
  expect(nameFor(own('release-fix', 'user'), [])).toBe('')
  expect(nameFor(own('pr-watch-devs'), [])).toBe('pr-watch-dev')
})

test('a second after the start, /rename pr-watch-dev', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'API-013')] })
  await start($)
  expect(calls.renamed).toEqual([])
  await clock.advance(1000)
  expect(calls.renamed).toEqual(['pr-watch-dev'])
})

test('a second session there becomes pr-watch-dev-2; a record whose process ended takes no name', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89'), other(2, 'pr-watch-dev'), other(3, 'pr-watch-dev-2')], gone: [3] })
  await start($, HOME + '/Workspace/pr-watch-tools')
  await clock.advance(1000)
  expect(calls.renamed).toEqual(['pr-watch-dev-2'])
})

test('already named (a reload, a resume): no rename', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-dev'), other(2, 'API-013')] })
  await start($)
  await clock.advance(1000)
  expect(calls.renamed).toEqual([])
})

test('a service repo: no rename', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('acme-orders-4f')] })
  await start($, HOME + '/Workspace/acme-orders')
  await clock.advance(1000)
  expect(calls.renamed).toEqual([])
})

test('a session nobody is at (claude -p): no rename', async ($, on) => {
  const { calls, clock } = stubs(on, [], { sessions: [own('pr-watch-89')] })
  await start($, HOME + '/Workspace/pr-watch', false)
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
