// The mod as a session runs it: where it starts, the command, the tool, the pane's presses, its clock and its spinners
import { expect, test } from 'claude-code/testing'
import { allRows, board, cardWidth } from '../hooks/lines.ts'
import { BOARD, callTool, command, CWD, FIXTURE, ghAsked, has, hasNot, mount, opened, opens, picked, said, sees, settle, start, stubs, type Calls } from './kit.ts'
import { BIN } from './engine.ts'
import { STORY, WORK } from './readkit.ts'

test('it starts only in an interactive session (in a repo with no folder under the tickets folder: away.test.ts)', async ($, on) => {
  const { calls } = stubs(on)
  await start($, false)
  expect(calls.runs.length).toBe(0)                 // a non-interactive start never even looks
  expect([calls.registered, calls.tools]).toEqual([[], []])
})

test('it asks the program which repo the folder is', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  expect(calls.runs).toContainEqual([BIN, 'probe', CWD])
  expect(calls.runs.some((r) => r[0]!.endsWith('/prw'))).toBe(false)
  expect(calls.tools).toEqual(['open'])
})

// The asks the mod made of the program for the board, as their JSON says
const boardAsks = (calls: Calls) => calls.runs.filter((r) => r[0] === BIN && r[1] === 'board').map((r) => JSON.parse(r[3]!))

test('a read asks the program for the board with the pick and the GitHub cache', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await command($, 'ABC-100')
  const [ask] = boardAsks(calls)
  expect([ask.key, ask.seen, ask.fresh, ask.keep_s]).toEqual(['ABC-100', null, false, 30])
  expect(calls.runs.filter((r) => r[0] === BIN && r[1] === 'board').every((r) => r[2] === CWD)).toBe(true)
  const ui = await mount($)
  await ui.press({ key: 'refresh' })
  expect(boardAsks(calls).at(-1)!.fresh).toBe(true)         // Refresh asks past gh's cache
})

test('in a service repo it adds the command and the tool, and a status line once the board is open (active.test.ts: not before)', async ($, on) => {
  const { calls, clock } = stubs(on, { store: picked() })
  await start($)
  expect(calls.registered).toEqual(['ticketboard'])
  expect(calls.tools).toEqual(['open'])
  await clock.advance(1000)
  await settle(clock, () => /new on Jira$/.test(calls.status.at(-1) || ''), 10000)
  expect(calls.status.at(-1)).toBe('ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353 · 5 new on Jira')
})

test('/ticketboard opens the pane, collapsed, at 80 and 95 columns', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  expect(await command($)).toEqual({})
  expect(calls.opened).toEqual(['ticketboard'])
  for (const columns of [80, 95]) {
    const ui = await mount($, columns)
    await has(ui, 'ABC-100')
    await has(ui, '11 of 18 steps')
    await has(ui, '61%')
    await has(ui, /^approved\s*$/)
    expect(await ui.find({ key: 'pr-353' })).toBeDefined()
    await has(ui, /^CI running\s*$/)
    await has(ui, /^drafted\s*$/)
    await has(ui, /^waits for #353\s*$/)
    await hasNot(ui, /^Hand over/)
    await has(ui, 'Wait for CI on PR #152, then for its review (ABC-102)')
    await ui.unmount()
  }
})

test('a press on a row opens its steps under it, and closes them again', async ($, on) => {
  stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'row-ABC-102' })
  await has(ui, /^Hand over/)
  await has(ui, 'PR #152 into feature/ABC-99 · CI running')
  await has(ui, 'after #150 merges')
  await ui.press({ key: 'row-ABC-102' })
  await hasNot(ui, /^Hand over/)
})

test('colours: green done, blue now, amber waiting', async ($, on) => {
  stubs(on)
  const ui = await opened($)
  expect((await ui.find({ type: 'Text', text: /^drafted\s*$/ }))?.props.color).toBe('warning')
  expect((await ui.find({ type: 'Text', text: /^CI running\s*$/ }))?.props.color).toBe('permission')
  expect((await ui.find({ type: 'Text', text: 'needs 0.1.60' }))?.props.color).toBe('warning')
})

test('the Desktop app draws the same board', async ($, on) => {
  stubs(on)
  const ui = await opened($, 95, 'desktop')
  await has(ui, /^CI running\s*$/)
  await has(ui, '61%')
})

test('the button opens WORK.md; there is no story-wide PR button', async ($, on) => {
  const { calls } = stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'work' })
  expect(opens(calls).length).toBe(1)
  expect(opens(calls)[0]).toMatch(/ABC-100\/WORK\.md$/)
  expect(await ui.find({ key: 'pr' })).toBeUndefined()
})

test('each PR number opens its PR: in its row, in the opened steps, in the stack', async ($, on) => {
  const { calls } = stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'pr-353' })
  await ui.press({ key: 'row-ABC-102' })
  await ui.press({ key: 'pr-ABC-102-152' })
  await ui.press({ key: 'pr-stack-149' })
  expect(opens(calls)).toEqual([
    'https://github.example/acme/acme-platform/pull/353',
    'https://github.example/acme/acme-invoices/pull/152',
    'https://github.example/acme/acme-invoices/pull/149',
  ])
})

test('Refresh reads again at once, past the gh cache', async ($, on) => {
  const { calls } = stubs(on)
  const ui = await opened($)
  const asked = ghAsked(calls)
  await command($)                                  // a read within 30 s: gh's answers come from the cache
  expect(ghAsked(calls)).toBe(asked)
  await ui.press({ key: 'refresh' })
  expect(ghAsked(calls)).toBeGreaterThan(asked)
})

test('Refresh reads Jira again at once, past its 2-minute cache', async ($, on) => {
  const { calls, clock, world } = stubs(on)
  world.fetched = []
  const ui = await opened($)
  await clock.advance(3000)                                 // the Jira card's first read, to its end
  await settle(clock, () => /on Jira$/.test(calls.status.at(-1) || ''), 5000)
  const asked = world.fetched!.length
  await ui.press({ key: 'refresh' })
  await settle(clock, () => world.fetched!.length > asked, 5000)
  expect(world.fetched!.length).toBeGreaterThan(asked)
})

test('the pane counts down to the next GitHub check, then asks GitHub', async ($, on) => {
  const { calls, clock } = stubs(on)
  const ui = await opened($)
  await clock.advance(1000)
  await sees(ui, clock, /^↻ 29s$/)
  const asked = ghAsked(calls)
  await clock.advance(9000)
  expect(ghAsked(calls)).toBe(asked)              // the 10 s read is a local one: gh's answers from the cache
  await sees(ui, clock, /^↻ (20|19)s$/)
  await clock.advance(20000)
  expect(ghAsked(calls)).toBeGreaterThan(asked)
  await sees(ui, clock, /^↻ (30|29)s$/)            // GitHub's read done: the corner counts again
})

test('/ticketboard KEY pins the story', async ($, on) => {
  stubs(on)
  await start($)
  await command($, 'abc-110')
  const ui = await mount($)
  await has(ui, 'ABC-110')
  await has(ui, /· {2}picked$/)
})

test('the tool opens the board for the key it is given', async ($, on) => {
  const { calls } = stubs(on)
  on('tool.call', () => ({ result: 'claude code answered' }) as never)
  await start($)
  const out = await callTool($, { tool: 'mcp__ticketboard__open', key: 'ABC-100' })
  expect(out.result).toBe('Ticket board open for ABC-100: ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353')
  expect(calls.opened).toEqual(['ticketboard'])
})

test('in a narrow terminal the tool says to type /ticketboard', async ($, on) => {
  const { calls } = stubs(on, { placed: false })
  on('tool.call', () => ({ result: 'claude code answered' }) as never)
  await start($)
  const out = await callTool($, { tool: 'mcp__ticketboard__open', key: 'ABC-100' })
  expect(out.result).toMatch(/Tell the user to type \/ticketboard/)
  expect(calls.toasts).toEqual(['The ticket board for ABC-100 is ready. Type /ticketboard to see it.'])
})

test('the tool says what is missing when there is no story folder yet', async ($, on) => {
  const { calls } = stubs(on)
  on('tool.call', () => ({ result: 'claude code answered' }) as never)
  await start($)
  const out = await callTool($, { tool: 'mcp__ticketboard__open', key: 'ABC-500' })
  expect(out.result).toMatch(/^No ticket board for ABC-500\. ABC-500 has no story folder in \/fixture\/tickets\. Save the export with the jira-ticket skill\. It needs the story folder/)
  expect(calls.opened).toEqual([])
})

test('only what runs moves: the CI running dot spins, nothing else is repainted', async ($, on) => {
  const { calls, clock } = stubs(on)
  await opened($)
  await clock.advance(250)
  expect([...new Set(calls.blits)]).toEqual(['spin-ABC-102'])
})

test('nothing spins when nothing runs', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ runs: {} }) })     // no CI running
  await opened($)
  await clock.advance(1000)
  expect(calls.blits).toEqual([])
})

test('bars are the thin ━, one unbroken line (block characters show seams)', async ($, on) => {
  stubs(on)
  const ui = await opened($)
  const bar = await ui.find({ type: 'Raster' })                          // the first painted thing: the story bar
  expect(bar?.props.rows).toBe(1)
  const words = new Uint32Array(Uint8Array.from(atob(String(bar?.props.cells)), (c) => c.charCodeAt(0)).buffer)
  const chars = Array.from({ length: words.length / 3 }, (_, i) => String.fromCodePoint(words[i * 3] || 32))
  expect(new Set(chars)).toEqual(new Set(['━']))
  const row = allRows(board(BOARD, 95, [])).find((r) => r.key === 'sub-ABC-102')
  expect(row?.segs.filter((x) => 't' in x && /^[━─]+$/.test(x.t)).length).toBe(6)
  expect(said(row)).toMatch(/━━ ━━ ━━ ━━ ━━ ──/)
})

test('loading the architecture skill marks that step at once, before WORK.md says so, kept for every session', async ($, on) => {
  const saved = new Map<string, unknown>()
  const fresh = FIXTURE.with({ head: 'main', local: ['main'], refs: { 'acme-invoices': ['main'] }, prs: {}, runs: {} }, { [WORK]: null, [STORY + '/BRIEFING.md']: null })
  const { clock } = stubs(on, { fake: fresh, store: saved })
  on('skill.prompt', ($, e) => ({ text: e.text }))
  await start($)
  await command($, 'ABC-100')                                 // a new ticket: its export saved, nothing started
  const ui = await mount($)
  await ui.press({ key: 'offer-show' })                       // the board asks first: no branch yet
  await sees(ui, clock, 'Check the architecture')
  await $.skill.prompt({ skill: 'check-architecture', text: 'The architecture repo.' })
  await sees(ui, clock, 'Survey the repo', 2000)
  expect(saved.get('planned')).toEqual({ 'ABC-100': ['Architecture'] })
  await $.skill.prompt({ skill: 'verify-changes', text: 'Not a planning step.' })
  expect(saved.get('planned')).toEqual({ 'ABC-100': ['Architecture'] })
})

test('Refresh in the stories view reads again and says so while it reads', async ($, on) => {
  const { calls, clock } = stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await clock.advance(3000)
  const before = calls.runs.length
  await ui.press({ key: 'refresh' })                          // the press waits for its read
  expect(calls.runs.length).toBeGreaterThan(before)
  await hasNot(ui, ' refreshing')
  await has(ui, /acme-invoices · branches and story folders/)
  const reading = board({ ...BOARD, stories: [] } as never, 95, [], '', { view: 'stories', checking: true })
  expect(said(allRows(reading)[0])).toMatch(/^▾ Stories +refreshing$/)          // while it reads
  expect(allRows(reading).at(-1)!.segs.some((s) => 'paint' in s)).toBe(true)    // and a spinner after Refresh
})

test('the buttons under the cards are as wide as a card', async ($, on) => {
  stubs(on)
  const ui = await opened($)
  for (const view of [undefined, 'view-stories']) {
    if (view) await ui.press({ key: view })
    expect((await ui.find({ key: 'w-buttons' }))?.props?.width).toBe(cardWidth(95))
  }
})

test('a card scrolled partly away keeps its hit layer to the rows that show, so the buttons under it take clicks', async ($, on) => {
  stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  expect((await ui.find({ key: 'hl-stories' }))?.props?.top).toBe(0)
  await ui.unmount()
  const scrolled = await mount($, 95, 'terminal', 5)
  expect((await scrolled.find({ key: 'hl-stories' }))?.props?.top).toBe(4)   // its first 4 rows above the window (0.28.4)
})
