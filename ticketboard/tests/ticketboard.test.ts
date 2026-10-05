import { expect, mock, test } from 'claude-code/testing'
import { allRows, board, cardWidth, innerWidth, rowWidth } from '../hooks/lines.js'
import BOARD from './fixture/board.js'

// Nothing real runs: process.run answers read.py's --probe and --json from the API-3654 fixture
const CWD = '/work/acme-orders'
const PROBE = { service: 'acme-orders', key: 'API-4272', branch: 'feature/API-4272' }
const NOT_A_SERVICE = { service: null, key: null }

const pane = (columns: number) => ({
  plugin: 'ticketboard',
  component: 'Pane',
  requestId: 'ticketboard',
  viewport: { columns: columns + 4, rows: 50 },
  props: { title: 'Ticket board', isFocused: false, bodyColumns: columns, placement: 'inline', scroll: { offset: 0, bodyRows: 45 }, view: {} },
}) as const

function stubs(on, opts: { probe?: object, board?: object, placed?: boolean } = {}) {
  const calls = { blits: [] as string[], runs: [] as string[][], registered: [] as string[], tools: [] as string[], status: [] as (string | undefined)[], toasts: [] as string[], opened: [] as string[] }
  const clock = mock.clock(on)
  on('session.start', ($, e) => ({ cwd: e.cwd }))
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: undefined }
  })
  on('tool.register', ($, e) => {
    calls.tools.push(e.name)
    return { value: undefined }
  })
  on('process.run', ($, e) => {
    calls.runs.push([...e.argv])
    const answer = e.argv.includes('--probe') ? (opts.probe || PROBE) : e.argv.includes('--json') ? (opts.board || BOARD) : null
    return { value: { exitCode: 0, stdout: answer ? JSON.stringify(answer) : '', stderr: '' } }
  })
  on('ui.status', ($, e) => {
    calls.status.push(e.text)
    return { value: undefined }
  })
  on('ui.toast', ($, e) => {
    calls.toasts.push(e.text)
    return { value: undefined }
  })
  on('ui.log', () => ({ value: undefined }))
  on('config.list', () => ({ value: [{ key: 'theme', value: 'dark' }] }))
  on('ui.blit', ($, e) => {
    calls.blits.push(e.key)
    return { value: {} }
  })
  on('ui.open', ($, e) => {
    calls.opened.push(e.id)
    return { value: opts.placed === false ? { isPlaced: false, reason: '100 columns, 144 needed unasked' } : { isPlaced: true } }
  })
  return { calls, clock }
}

const start = ($, isInteractive = true, cwd = CWD) => $.session.start({ surface: 'terminal', isInteractive, cwd })
const has = async (ui, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeDefined()
const hasNot = async (ui, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeUndefined()

test('it starts only in an interactive session in a service repo', async ($, on) => {
  const { calls } = stubs(on, { probe: NOT_A_SERVICE })
  await start($)
  await start($, false)
  expect(calls.registered).toEqual([])
  expect(calls.tools).toEqual([])
  // the non-interactive start never even asks read.py
  expect(calls.runs.length).toBe(1)
})

test('in a service repo it adds the command and the tool, and a status line', async ($, on) => {
  const { calls, clock } = stubs(on)
  await start($)
  expect(calls.registered).toEqual(['ticketboard'])
  expect(calls.tools).toEqual(['open'])
  await clock.advance(1000)
  expect(calls.status.at(-1)).toBe('API-3654 · 11/18 · 4271 waits merge · 4272 CI running · 4273 waits #353')
})

test('/ticketboard opens the pane, collapsed, at 80 and 95 columns', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  expect(await $.command.run({ command: 'ticketboard', args: '' })).toEqual({})
  expect(calls.opened).toEqual(['ticketboard'])
  for (const columns of [80, 95]) {
    const ui = await $.ui.mount({ ...pane(columns), surface: 'terminal' })
    await has(ui, 'API-3654')
    await has(ui, '11 of 18 steps')
    await has(ui, '61%')
    await has(ui, /^waits merge\s*$/)
    expect(await ui.find({ key: 'pr-353' })).toBeDefined()
    await has(ui, /^CI running\s*$/)
    await has(ui, /^drafted\s*$/)
    await has(ui, /^waits #353\s*$/)
    await hasNot(ui, /^Hand over/)
    await has(ui, 'CI on PR #152 finishes, then review (API-4272)')
    await ui.unmount()
  }
})

test('a press on a row opens its steps under it, and closes them again', async ($, on) => {
  stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'row-API-4272' })
  await has(ui, /^Hand over/)
  await has(ui, 'PR #152 into feature/API-4270 · CI 402668: 3 passed, 1 running')
  await has(ui, 'after #150 merges')
  await ui.press({ key: 'row-API-4272' })
  await hasNot(ui, /^Hand over/)
})

test('colours: green done, blue now, amber waiting', async ($, on) => {
  stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  expect((await ui.find({ type: 'Text', text: /^drafted\s*$/ })).props.color).toBe('warning')
  expect((await ui.find({ type: 'Text', text: /^CI running\s*$/ })).props.color).toBe('permission')
  expect((await ui.find({ type: 'Text', text: 'needs 0.1.60' })).props.color).toBe('warning')
})

test('the Desktop app draws the same board', async ($, on) => {
  stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'desktop' })
  await has(ui, /^CI running\s*$/)
  await has(ui, '61%')
})

test('the buttons open WORK.md and the channel; there is no story-wide PR button', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  for (const key of ['work', 'channel']) await ui.press({ key })
  const opens = calls.runs.filter((r) => r[0] === '/usr/bin/open').map((r) => r[1])
  expect(opens.length).toBe(2)
  expect(opens[0]).toMatch(/API-3654\/WORK\.md$/)
  expect(opens[1]).toMatch(/CHANNEL-ORDERS-PLATFORM\.md$/)
  expect(await ui.find({ key: 'pr' })).toBeUndefined()
})

test('each PR number opens its PR: in its row, in the opened steps, in the stack', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'pr-353' })
  await ui.press({ key: 'row-API-4272' })
  await ui.press({ key: 'pr-API-4272-152' })
  await ui.press({ key: 'pr-stack-149' })
  const opens = calls.runs.filter((r) => r[0] === '/usr/bin/open').map((r) => r[1])
  expect(opens).toEqual([
    'https://github.example/acme/acme-platform/pull/353',
    'https://github.example/acme/acme-orders/pull/152',
    'https://github.example/acme/acme-orders/pull/149',
  ])
})

test('the stack card draws the chain from main up, other stories dim', () => {
  const stack = board(BOARD, 95, []).find((n) => n.key === 'stack')
  const text = stack.rows.map((r) => r.segs.map((s) => (s.btn ? s.btn.label : s.t)).join('').trimEnd())
  expect(text.slice(0, 2)).toEqual(['STACK', 'main'])
  expect(stack.rows[2].segs.map((s) => (s.btn ? s.btn.label : s.t)).join('')).toMatch(/^╰─ #149  API-4268 +other story$/)
  expect(stack.rows[3].segs.map((s) => (s.btn ? s.btn.label : s.t)).join('')).toMatch(/^ {3}╰─ #150  API-4270 +other story$/)
  expect(stack.rows[4].segs.map((s) => (s.btn ? s.btn.label : s.t)).join('')).toMatch(/^ {6}╰─ #152  API-4272  Publish settleGeneration.* +● CI running$/)
})

test('Refresh reads again at once, past the gh cache', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'refresh' })
  expect(calls.runs.at(-1)).toContain('--fresh')
})

test('the pane counts down to the next GitHub check, then asks GitHub', async ($, on) => {
  const { calls, clock } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await clock.advance(1000)
  await has(ui, '↻ 29s')
  const fresh = () => calls.runs.filter((r) => r.includes('--fresh')).length
  await clock.advance(9000)
  expect(fresh()).toBe(0)                       // the 10 s read is a local one
  await has(ui, '↻ 20s')
  await clock.advance(20000)
  expect(fresh()).toBe(1)
  await has(ui, '↻ 30s')
})

test('/ticketboard KEY pins the story', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: 'api-3654' })
  const read = calls.runs.find((r) => r.includes('--json'))
  expect(read.slice(-2)).toEqual(['--key', 'API-3654'])
})

test('the tool opens the board for the key it is given', async ($, on) => {
  const { calls } = stubs(on)
  on('tool.call', () => ({ result: 'claude code answered' }))
  await start($)
  const out = await $.tool.call({ tool: 'mcp__ticketboard__open', key: 'API-3654' })
  expect(out.result).toBe('Ticket board open for API-3654: API-3654 · 11/18 · 4271 waits merge · 4272 CI running · 4273 waits #353')
  expect(calls.opened).toEqual(['ticketboard'])
})

test('in a narrow terminal the tool says to type /ticketboard', async ($, on) => {
  const { calls } = stubs(on, { placed: false })
  on('tool.call', () => ({ result: 'claude code answered' }))
  await start($)
  const out = await $.tool.call({ tool: 'mcp__ticketboard__open', key: 'API-3654' })
  expect(out.result).toMatch(/Tell the user to type \/ticketboard/)
  expect(calls.toasts).toEqual(['Ticket board for API-3654 is ready: type /ticketboard'])
})

test('the tool says what is missing when there is no story folder yet', async ($, on) => {
  const { calls } = stubs(on, { board: { ok: false, service: 'acme-orders', why: 'no story folder for API-5000' } })
  on('tool.call', () => ({ result: 'claude code answered' }))
  await start($)
  const out = await $.tool.call({ tool: 'mcp__ticketboard__open', key: 'API-5000' })
  expect(out.result).toMatch(/^No ticket board for API-5000: no story folder for API-5000\. It needs the story folder/)
  expect(calls.opened).toEqual([])
})

test('only what runs moves: the CI running dot spins, nothing else is repainted', async ($, on) => {
  const { calls, clock } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await clock.advance(250)
  expect([...new Set(calls.blits)]).toEqual(['spin-API-4272'])
})

test('nothing spins when nothing runs', async ($, on) => {
  const quiet = { ...BOARD, subtasks: BOARD.subtasks.map((s) => (s.group === 'running' ? { ...s, group: 'waiting', tone: 'amber' } : s)) }
  const { calls, clock } = stubs(on, { board: quiet })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await clock.advance(1000)
  expect(calls.blits).toEqual([])
})

test('every line fits its card at 80 and 95 columns, collapsed and opened', () => {
  for (const columns of [80, 95]) {
    for (const opened of [[], ['API-4271', 'API-4272', 'API-4273']]) {
      for (const node of board(BOARD, columns, opened)) {
        if (node.k === 'card') for (const row of node.rows) expect(rowWidth(row)).toBeLessThan(innerWidth(columns) + 1)
        else expect(rowWidth(node)).toBeLessThan(cardWidth(columns) + 1)
      }
    }
  }
})

test('the board is cards: story, subtasks, acceptance, next, then the buttons', () => {
  expect(board(BOARD, 95, []).map((n) => n.k + ':' + n.key)).toEqual(
    ['card:story', 'card:subtasks', 'card:stack', 'card:acceptance', 'card:next', 'row:buttons'])
})

test('two active subtasks carry the edge, the others none', () => {
  const edges = allRows(board(BOARD, 95, [])).filter((r) => r.key.startsWith('sub-api')).map((r) => [r.key, r.segs[0].t])
  expect(edges).toEqual([['sub-API-4271', '▎'], ['sub-API-4272', '▎'], ['sub-API-4273', ' ']])
})

test('a long AC range keeps a gap before its text', () => {
  const data = { ...BOARD, acceptance: { total: 7, met: 5, groups: [{ state: 'met', mark: '✓', tone: 'green', acs: 'AC 1–4, 7', what: 'met in API-3855', need: '' }] } }
  const row = allRows(board(data, 95, [])).find((r) => r.key === 'acc-AC 1–4, 7')
  expect(row.segs.map((s) => s.t || '').join('')).toBe('✓ AC 1–4, 7  met in API-3855')
})

test('acceptance is grouped by state, not one mark per AC', () => {
  const text = (r) => r.segs.map((s) => s.t || '').join('')
  const acs = allRows(board(BOARD, 95, [])).filter((r) => r.key.startsWith('acc-')).map(text)
  expect(acs.length).toBe(3)
  expect(acs[0]).toMatch(/^ACCEPTANCE +0 of 6 met$/)
  expect(acs[1]).toBe('◐ AC 2–6   tests drafted in API-4273')
  expect(acs[2]).toBe('○ AC 1     OrderSettled schema declares optional integer  ·  needs 0.1.60')
  // the same at 95 columns: "needs" follows the text, it is not pushed to the edge
  const wide = allRows(board(BOARD, 95, [])).find((r) => r.key === 'acc-AC 1')
  expect(wide.segs.map((s) => s.t || '').join('')).toBe(acs[2])
})
