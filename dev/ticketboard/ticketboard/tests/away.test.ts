// Outside a service repo (its name has no folder under the tickets folder: the architecture repo, say), /ticketboard KEY
// shows the story, read from its own repo beside this one, and names the session after its own repo. Nothing more
// there: no tool, no Stories view, no question, no merge notice. What the program reads there is its own tests'
// (crates/ticketboard answer.rs, locate.rs); here is what the board does with it.
import { expect, test } from 'claude-code/testing'
import { allRows, board as layout } from '../hooks/lines.ts'
import type { BoardData } from '../hooks/model.ts'
import { cardOf, command, fits, has, hasNot, mount, said, settle, start, stubs, type Calls } from './kit.ts'
import BOARDS from './fixture/boards.js'

const AWAY = '/work/acme-architecture'
const shows = (calls: Calls, key: string) => (calls.status.at(-1) || '').startsWith(key + ' · ')
const NO_FOLDER = 'acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123.'

test('layout: away, the story card names the repo its branch is in, and there is no Show stories', () => {
  const d = BOARDS['away, ABC-100']!.board as BoardData            // what the program answers in the away world
  fits(d)
  expect(said(cardOf(layout(d, 95), 'story').find((r) => r.key === 'meta'))).toContain('acme-invoices on feature/ABC-102')
  expect(allRows(layout(d, 95)).flatMap((r) => r.segs).some((s) => 'btn' in s && s.btn.key === 'view-stories')).toBe(false)
  expect(allRows(layout({ ...d, away: undefined }, 95)).flatMap((r) => r.segs).some((s) => 'btn' in s && s.btn.key === 'view-stories')).toBe(true)
})

test('outside a service repo /ticketboard is there and the open tool is not; with no key it says why and opens nothing', async ($, on) => {
  const { calls } = stubs(on, { scenario: 'away' })
  await start($, true, AWAY)
  expect([calls.registered, calls.tools]).toEqual([['ticketboard'], []])
  await command($)
  expect([calls.toasts, calls.opened]).toEqual([[NO_FOLDER], []])
})

test('/ticketboard KEY outside a service repo shows the story, asks nothing, names the session after its own repo; a wrong key keeps it', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls, clock } = stubs(on, { scenario: 'away', store: saved })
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
  const { calls, clock } = stubs(on, { scenario: 'away', store: new Map<string, unknown>([['pick:s-own', 'ABC-110']]) })
  await start($, true, AWAY)
  await settle(clock, () => shows(calls, 'ABC-110'))
  await command($)
  expect([shows(calls, 'ABC-110'), calls.opened, calls.toasts]).toEqual([true, ['ticketboard'], []])
})

test('outside a service repo a merged PR is not told to the session (notices.test.ts: it is in a service repo)', async ($, on) => {
  const { calls, clock, world } = stubs(on, { scenario: 'away' })
  await start($, true, AWAY)
  await command($, 'ABC-100')
  const ui = await mount($)
  await clock.advance(2000)
  world.scenario = 'away, PR merged'
  await ui.press({ key: 'refresh' })
  await settle(clock, () => /^#353 merged/.test(String(calls.status.at(-1))) || calls.prompts.length > 0)
  await clock.advance(2000)
  expect([calls.prompts, shows(calls, 'ABC-100')]).toEqual([[], true])
})

test('outside a service repo a new comment is not told to the session either', async ($, on) => {
  const { calls, clock } = stubs(on, { scenario: 'away, a thread' })
  await start($, true, AWAY)
  await command($, 'ABC-100')
  await mount($)
  await clock.advance(10000)
  expect([calls.prompts, shows(calls, 'ABC-100')]).toEqual([[], true])
})
