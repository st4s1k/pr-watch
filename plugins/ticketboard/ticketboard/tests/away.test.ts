// Outside a service repo (its name has no folder under the tickets folder: the architecture repo, say), /ticketboard KEY
// shows the story, read from its own repo beside this one, and names the session after its own repo. Nothing more
// there: no tool, no Stories view, no question, no merge notice.
import { expect, test } from 'claude-code/testing'
import { allRows, board as layout } from '../hooks/lines.ts'
import type { BoardData, Data } from '../hooks/model.ts'
import { build } from '../hooks/reader/build.ts'
import { cardOf, command, FIXTURE, fits, has, hasNot, mount, said, settle, start, stubs, type Calls } from './kit.ts'
import { board, FAKE, TICKETS } from './readkit.ts'

const AWAY = '/work/acme-architecture'
const readAway = (key: string, facts = FAKE): Promise<Data> =>
  build(facts, { cwd: AWAY, key, tickets: TICKETS, state: '', jiraSeen: null, now: '12:52' })
const shows = (calls: Calls, key: string) => (calls.status.at(-1) || '').startsWith(key + ' · ')
const NO_FOLDER = 'acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123.'

test('reader: a key read outside a service repo gives the board its own repo gives, marked away, with the session\'s repo', async () => {
  const d = await readAway('ABC-100')
  if (!d.ok) throw new Error(d.why)
  const { away, ...rest } = d
  expect([away, rest.repo]).toEqual([true, 'architecture'])         // for the session's name
  expect({ ...rest, repo: 'invoices' }).toEqual(await board({ key: 'ABC-100' }))
  expect((await readAway('ABC-102')).ok).toBe(true)                   // a subtask's key: its story
})

test('reader: outside a service repo, no key, a key with no story folder, a story whose repo is not beside it: why', async () => {
  expect(await readAway('')).toEqual({ ok: false, why: NO_FOLDER, me: { name: 'ABC-100', sessionId: 's-own' } })   // me: the kept pick
  expect(await readAway('ABC-500')).toMatchObject({ ok: false, why: 'ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill.' })
  expect(await readAway('ABC-100', FAKE.with({ siblings: ['acme-platform'] }))).toMatchObject(
    { ok: false, why: 'ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture.' })
})

test('layout: away, the story card names the repo its branch is in, and there is no Show stories', async () => {
  const d = (await readAway('ABC-100')) as BoardData
  fits(d)
  expect(said(cardOf(layout(d, 95), 'story').find((r) => r.key === 'meta'))).toContain('acme-invoices on feature/ABC-102')
  expect(allRows(layout(d, 95)).flatMap((r) => r.segs).some((s) => 'btn' in s && s.btn.key === 'view-stories')).toBe(false)
  expect(allRows(layout({ ...d, away: undefined }, 95)).flatMap((r) => r.segs).some((s) => 'btn' in s && s.btn.key === 'view-stories')).toBe(true)
})

test('outside a service repo /ticketboard is there and the open tool is not; with no key it says why and opens nothing', async ($, on) => {
  const { calls } = stubs(on)
  await start($, true, AWAY)
  expect([calls.registered, calls.tools]).toEqual([['ticketboard'], []])
  await command($)
  expect([calls.toasts, calls.opened]).toEqual([[NO_FOLDER], []])
})

test('/ticketboard KEY outside a service repo shows the story, asks nothing, names the session after its own repo; a wrong key keeps it', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls, clock } = stubs(on, { store: saved })
  await start($, true, AWAY)
  await command($, 'ABC-100')
  expect([calls.opened, shows(calls, 'ABC-100'), saved.get('pick:s-own')]).toEqual([['ticketboard'], true, 'ABC-100'])
  await settle(clock, () => calls.commands.length > 0)
  expect(calls.commands).toEqual(['/rename INV-7-architecture'])  // not INV-7-invoices: that is the invoices session's
  const ui = await mount($)
  await has(ui, /acme-invoices on feature\/ABC-102/)
  await command($, 'ABC-140')                                  // no branch yet: shown, not asked about
  expect(shows(calls, 'ABC-140')).toBe(true)
  await hasNot(ui, /Start the ticket workflow/)
  await command($, 'ABC-500')                                  // no story folder: said, and ABC-140 stays
  expect([calls.toasts.at(-1), shows(calls, 'ABC-140'), saved.get('pick:s-own')])
    .toEqual(['ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill.', true, 'ABC-140'])
  await has(ui, /^ABC-140$/)
  await clock.advance(3000)
  expect(calls.commands).toEqual(['/rename INV-7-architecture', '/rename INV-9-architecture'])   // no /ticket-workflow
})

test('outside a service repo a new start shows the kept pick again', async ($, on) => {
  const { calls, clock } = stubs(on, { store: new Map<string, unknown>([['pick:s-own', 'ABC-110']]) })
  await start($, true, AWAY)
  await settle(clock, () => shows(calls, 'ABC-110'))
  await command($)
  expect([shows(calls, 'ABC-110'), calls.opened, calls.toasts]).toEqual([true, ['ticketboard'], []])
})

test('outside a service repo a merged PR is not told to the session (notices.test.ts: it is in a service repo)', async ($, on) => {
  const { calls, clock, world } = stubs(on)
  await start($, true, AWAY)
  await command($, 'ABC-100')
  const ui = await mount($)
  await clock.advance(2000)
  world.fake = FIXTURE.with({ prs: { ...FIXTURE.f.prs!, 'feature/ABC-101': { ...FIXTURE.f.prs!['feature/ABC-101']!, state: 'MERGED' } } })
  await ui.press({ key: 'refresh' })
  await settle(clock, () => /^#353 merged/.test(String(calls.status.at(-1))) || calls.prompts.length > 0)
  await clock.advance(2000)
  expect([calls.prompts, shows(calls, 'ABC-100')]).toEqual([[], true])
})

test('outside a service repo a new comment is not told to the session either', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ pulls: { '152': { reviewThreads: { nodes: [{ id: 'T1', isResolved: false, path: 'src/A.kt', line: 3,
    comments: { nodes: [{ id: 'C1', url: 'https://github.example/c1', body: 'Why null?', author: { login: 'rev.one', __typename: 'User' } }] } }] } } } }) })
  await start($, true, AWAY)
  await command($, 'ABC-100')
  await mount($)
  await clock.advance(10000)
  expect([calls.prompts, shows(calls, 'ABC-100')]).toEqual([[], true])
})
