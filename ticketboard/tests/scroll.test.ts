// The Sessions card scrolls as devboard's lists do (scroll.ts, rows/sessions.ts): six at a time with ▲ ▼, the ended
// conversations folded; a click selects it, then its keys and the wheel over it move it, and elsewhere the pane scrolls
import { expect, test } from 'claude-code/testing'
import { allRows, board, cardBox, hiddenRows } from '../hooks/lines.ts'
import type { BoardData, Convos, Session } from '../hooks/model.ts'
import { SHOWN } from '../hooks/rows/sessions.ts'
import { STEP_MS, wheel } from '../hooks/scroll.ts'
import { BOARD, clickHead, FIXTURE, opened, said, settle, stubs } from './kit.ts'

const live = (n: number): Session[] => Array.from({ length: n }, (_, i) => ({ name: 'acme-' + (i + 1), sessionId: 's-' + i, repo: 'acme-invoices',
  branch: 'main', status: 'idle', for_s: 60 }))
const endedConvo = (n: number): Convos => Object.fromEntries(Array.from({ length: n }, (_, i) => ['gone-' + i,
  { name: 'gone-' + i, msgs: [{ dir: 'in' as const, at: '10:0' + i, text: 'hello ' + i }] }]))
const rowsOf = (data: BoardData, talk: object) => {
  const nodes = board(data, 95, [], '', { talk, fold: { sessions: true } })
  return allRows(nodes.filter((n) => n.k === 'card' && n.key === 'sessions'))
}
const header = (rows: ReturnType<typeof rowsOf>) => said(rows.find((r) => r.key === 'sess-h'))

test('six sessions at a time, ▲ ▼ and where it is in the title; the ended ones fold into one row', () => {
  const data = { ...BOARD, sessions: live(14) }
  const first = rowsOf(data, {})
  expect(header(first)).toMatch(/^▾ Sessions +1–6 of 14 +on this Mac  ▲ ▼$/)
  expect(first.filter((r) => /^sess-s-/.test(r.key)).map((r) => r.key)).toEqual(['sess-s-0', 'sess-s-1', 'sess-s-2', 'sess-s-3', 'sess-s-4', 'sess-s-5'])
  expect(header(rowsOf(data, { top: 99 }))).toMatch(/9–14 of 14/)                    // past the end: the last page
  const folded = rowsOf(data, { convo: endedConvo(3) })
  expect(said(folded.at(-1))).toBe(' ▸ 3 ended')
  expect(folded.some((r) => r.key === 'sess-gone-0')).toBe(false)
  const open = rowsOf(data, { convo: endedConvo(3), showEnded: true, top: 14 })
  expect([header(open).match(/\d+–\d+ of \d+/)?.[0], said(open.at(-1))]).toEqual(['12–17 of 17', ' ▾ 3 ended'])
  expect(open.some((r) => r.key === 'sess-gone-2')).toBe(true)
  expect(header(rowsOf({ ...BOARD, sessions: live(SHOWN) }, {}))).toMatch(/^▾ Sessions +on this Mac$/)   // fits: no arrows
})

test('the wheel over the selected card moves it a session a step, slowly; at its ends it keeps it; elsewhere the pane scrolls', () => {
  const data = { ...BOARD, sessions: live(14) }
  const nodes = board(data, 95, [], '', { talk: { selected: true } })
  const box = cardBox(nodes, 95, 'sessions')!
  expect(box.height).toBe(allRows(nodes.filter((n) => n.k === 'card' && n.key === 'sessions')).length + 2)
  expect(cardBox(nodes, 95, 'story')).toEqual({ top: 1, left: 2, width: 91, height: (nodes[0]!.k === 'card' ? nodes[0]!.rows.length : 0) + 2 })
  // The rows of a card above the pane's window: none until the top margin is gone, then one a row, at most all of it
  expect([0, 1, 3, 999].map((offset) => hiddenRows(nodes, 0, offset))).toEqual([0, 0, 2, cardBox(nodes, 95, 'story')!.height])
  expect(hiddenRows(nodes, nodes.length - 1, box.top + box.height)).toBe(0)
  const over = { row: box.top + 2, column: box.left + 5 }
  const base = { box, offset: 0, n: 14, top: 0, now: 1000, last: 0, selected: true }
  expect(wheel({ ...base, by: 1, pointer: over, selected: false })).toBe(null)          // not selected: the pane scrolls
  expect(wheel({ ...base, by: 1, pointer: over })).toBe(1)
  expect(wheel({ ...base, by: 5, pointer: over })).toBe(1)                            // a crowd of ticks is still one session
  expect(wheel({ ...base, by: 1, pointer: over, last: 1000 - STEP_MS + 1 })).toBe(0)   // too soon after the last move
  expect(wheel({ ...base, by: -1, pointer: over })).toBe(0)                           // at the top: the card keeps the tick
  expect(wheel({ ...base, by: 1, pointer: over, top: 8 })).toBe(8)                    // at the bottom too
  expect(wheel({ ...base, by: 1, pointer: { ...over, row: over.row - 10 }, offset: 10 })).toBe(1)   // the pane scrolled down
  expect(wheel({ ...base, by: 1, pointer: { row: 2, column: 5 } })).toBe(null)        // over another card: the pane scrolls
  expect(wheel({ ...base, by: 1, pointer: over, n: SHOWN })).toBe(null)              // shown whole
  expect(wheel({ ...base, by: 1 })).toBe(1)                                           // an arrow key
  expect(wheel({ ...base, by: 30 })).toBe(6)                                          // a page key
})

test('a click in the card selects it, its edge blue; its keys, ▲ ▼ and the wheel move it; a click anywhere else lets it go', async ($, on) => {
  const dir = await FIXTURE.sessionsDir()
  const files = Object.fromEntries(Array.from({ length: 10 }, (_, i) => [dir + '/' + (300 + i) + '.json', JSON.stringify({ pid: 300 + i,
    sessionId: 's-many-' + i, cwd: '/work/acme-invoices', kind: 'interactive', entrypoint: 'cli', name: 'acme-' + i, status: 'idle', statusUpdatedAt: 900000 })]))
  const fake = FIXTURE.with({ alive: [...FIXTURE.f.alive!, ...Array.from({ length: 10 }, (_, i) => 300 + i)] }, files)
  const { clock } = stubs(on, { fake })
  on('ui.focus', () => ({}) as never)                                                 // the engine's own: the ring moves
  const ui = await opened($)
  const title = async () => (await ui.find({ key: 'sess-h' }))?.text || ''
  const edge = async () => (await ui.find({ key: 'sessions' }))?.props.borderColor
  await settle(clock, () => true)
  expect(await title()).toMatch(/13 on this Mac · \d+ busy$/)                         // no conversation: one line
  expect(await edge()).toBeUndefined()
  await ui.pointer({ type: 'down', x: 1, y: 2, button: 'left', in: 'hit-sessions' })   // under its heading
  expect(await edge()).toBe('permission')
  expect(await title()).toMatch(/1–6 of 13/)                                         // selected: open
  await ui.key({ key: 'down', in: 'hit-sessions' })
  expect(await title()).toMatch(/2–7 of/)
  await ui.press({ key: 'sess-down' })
  expect(await title()).toMatch(/8–13 of 13/)                                            // a page, to the end
  await ui.press({ key: 'sess-up' })
  await ui.press({ key: 'sess-up' })
  expect(await title()).toMatch(/1–6 of/)
  await $.ui.scroll({ component: 'Pane', requestId: 'ticketboard', by: 1, offset: 1, bodyRows: 40, contentRows: 80, origin: { kind: 'person' } } as never)
  expect(await title()).toMatch(/2–7 of/)                                             // an arrow key while it is selected
  await clock.advance(1000)
  await $.ui.focus({ component: 'Pane', requestId: 'ticketboard', plugin: 'ticketboard', element: 'refresh', origin: { kind: 'person' } } as never)
  expect(await edge()).toBeUndefined()                                                // a click elsewhere lets it go
  for (const elsewhere of ['story', 'subtasks', 'buttons', 'gap-1', 'left', 'bottom']) {   // another card, the button row, a gap, the margins
    await ui.pointer({ type: 'down', x: 1, y: 2, button: 'left', in: 'hit-sessions' })
    expect(await edge()).toBe('permission')
    await ui.pointer({ type: 'down', x: 1, y: 2, button: 'left', in: 'hit-' + elsewhere })
    expect([elsewhere, await edge()]).toEqual([elsewhere, undefined])
  }
  expect(await ui.find({ key: 'refresh' })).toBeDefined()                            // the buttons are still drawn, over the layers
})

test('with no conversation going the card is one line: how many sessions, how many busy; a conversation opens it by itself', () => {
  const data = { ...BOARD, sessions: live(14).map((s, i) => (i < 2 ? { ...s, status: 'busy' } : s)) }
  const shut = allRows(board(data, 95, [], '', { talk: {} }).filter((n) => n.k === 'card' && n.key === 'sessions'))
  expect(shut.length).toBe(1)
  expect(said(shut[0])).toMatch(/^▸ Sessions +14 on this Mac · 2 busy$/)
  const talking = allRows(board(data, 95, [], '', { talk: { convo: endedConvo(1) } }).filter((n) => n.k === 'card' && n.key === 'sessions'))
  expect(said(talking[0])).toMatch(/^▾ Sessions /)
  expect(allRows(board(data, 95, [], '', { talk: { convo: endedConvo(1) }, fold: { sessions: false } })).filter((r) => r.key.startsWith('sess-')).length).toBe(1)
})

test('a click on the heading opens and folds the card; the board keeps the choice through a refresh', async ($, on) => {
  const { clock } = stubs(on)
  const ui = await opened($)
  const head = async () => (await ui.find({ key: 'sess-h' }))?.text || ''
  expect(await head()).toMatch(/^▸ Sessions /)
  expect(await ui.find({ key: 'message-s-platform' })).toBeUndefined()
  await clickHead(ui, 'sessions')
  expect(await head()).toMatch(/^▾ Sessions /)
  expect(await ui.find({ key: 'message-s-platform' })).toBeDefined()
  await ui.press({ key: 'refresh' })
  await clock.advance(2000)
  expect(await head()).toMatch(/^▾ Sessions /)
  await clickHead(ui, 'sessions')
  expect(await head()).toMatch(/^▸ Sessions /)
})
