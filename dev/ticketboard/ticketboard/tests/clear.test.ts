// A /clear or a resume gives the session a new id, and the name is set before the board tells anything (2026-11-08, the
// ticket session ORD-028-orders: a comment told on 11-05 came again after a /clear, and a plain /rename line ran after it)
import { expect, test } from 'claude-code/testing'
import { BOARD, CWD, FIXTURE, command, opened, settle, start, stubs } from './kit.ts'

const user = (login: string) => ({ login, __typename: 'User' })
const PULL = { reviewThreads: { nodes: [{ id: 'T1', isResolved: false, path: 'src/Invoice.kt', line: 42, originalLine: 40,
  comments: { nodes: [{ id: 'C1', url: 'https://github.example/c1', body: 'Why null?', author: user('rev.one') }] } }] } }
const SEEN = ['jira:ABC-102:0', 'C1']                           // the fixture's Jira comment and the thread, both told before
const KEY = 'comments:ABC-100:invoices'                    // the story and the repo: what a /clear keeps

// The fixture's own session, as it is after a /clear: another id, and the name it had
async function cleared(name = 'INV-7-invoices') {
  const file = (await FIXTURE.sessionsDir()) + '/101.json'
  return { [file]: JSON.stringify({ ...JSON.parse(FIXTURE.fs[file]!), sessionId: 's-cleared', name }) }
}

test('a /clear tells no comment or CI news again that the story was told', async ($, on) => {
  const store = new Map<string, unknown>([[KEY, SEEN], ['ci:ABC-100:invoices', []]])
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ pulls: { '152': PULL } }, await cleared()), store })
  await opened($)
  await clock.advance(6000)
  expect(calls.prompts).toEqual([])
})

test('the store of the session id, from before, moves over to the story key and nothing is told', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', SEEN], ['ci:s-own', ['a key']]])
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ pulls: { '152': PULL } }), store })
  await opened($)
  await clock.advance(6000)
  expect([calls.prompts, store.get(KEY), store.get('ci:ABC-100:invoices')]).toEqual([[], SEEN, ['a key']])
})

test('after a /clear a new thread is still told, once', async ($, on) => {
  const store = new Map<string, unknown>([[KEY, ['jira:ABC-102:0']]])
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ pulls: { '152': PULL } }, await cleared()), store })
  await opened($)
  await settle(clock, () => calls.prompts.length > 0, 20000)
  await clock.advance(5000)
  expect(calls.prompts).toHaveLength(1)
  expect(store.get(KEY)).toEqual(SEEN)
})

test('a session already named right gets no /rename line, after a pick or a reload', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ siblings: ['acme-orders'] }, await cleared('INV-8-invoices')) })
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })
  await clock.advance(3000)
  expect(calls.commands).toEqual([])
})

test('no comment goes out before the rename has run', async ($, on) => {
  let release: () => void = () => {}
  const gate = new Promise<void>((resolve) => { release = resolve })
  on('command.run', { command: 'rename' }, async ($, e, next) => {                       // /rename waits for an idle session
    await gate
    return next(e)
  })
  const store = new Map<string, unknown>([[KEY, ['jira:ABC-102:0']]])
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ pulls: { '152': PULL } }, await cleared('ABC-100')), store })   // named ABC-100: /rename is due
  await start($)
  await command($, 'ABC-100')                                                  // a pick names the session
  await clock.advance(4000)
  expect(calls.prompts).toEqual([])                                                    // the rename is under way: nothing else goes out
  release()
  await settle(clock, () => calls.prompts.length > 0, 20000)
  expect([calls.commands, calls.prompts.length]).toEqual([['/rename INV-7-invoices'], 1])
})

test('a /clear names the session through the title of SessionStart, before any prompt; a first start and a named session do not', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ siblings: ['acme-orders'] }) })
  on('classic.SessionStart', () => ({}))                                          // what lies beneath: no settings hook
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })
  await settle(clock, () => calls.commands.length > 0)
  const title = async (e: object) => (await $.classic.SessionStart({ cwd: CWD, ...e } as never)).sessionTitle
  expect(await title({ source: 'clear' })).toBe('INV-8-invoices')
  expect(await title({ source: 'clear', session_title: 'mine' })).toBeUndefined()   // it has a title already
  expect(await title({ source: 'startup' })).toBeUndefined()                      // a new session is no one's before
  expect(await title({ source: 'clear', cwd: '/work/other' })).toBeUndefined()
})
