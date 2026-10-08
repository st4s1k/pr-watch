// Which story the board shows: the Stories view (rows/stories.ts) and a pick; and one key with a row per repo
import { expect, test } from 'claude-code/testing'
import { allRows, board, cardWidth, innerWidth, rowWidth } from '../hooks/lines.ts'
import type { BoardData, StoryRow, Subtask } from '../hooks/model.ts'
import { answers, BOARD, command, FIXTURE, fits, has, hasNot, mount, opened, opens, said, settle, start, stubs, type Calls } from './kit.ts'
import { STORY, WORK } from './readkit.ts'

const ABC_110 = ['/fixture/tickets/acme-invoices/ABC-90/ABC-110/ABC-110.xml', '/fixture/tickets/acme-invoices/ABC-90/ABC-110/ABC-111.xml']
const shows = (calls: Calls, key: string) => (calls.status.at(-1) || '').startsWith(key + ' · ')

test('the stories view: s lists the stories of the local branches, each with its branches; a press shows its board; closed ones fold', async ($, on) => {
  const { calls } = stubs(on, { fake: FIXTURE.with({ local: [...FIXTURE.f.local!, 'feature/ABC-130-fix'] }) })   // a closed story's branch
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await has(ui, /^Stories/)
  await has(ui, 'acme-invoices · branches and story folders')
  await has(ui, 'no branch yet')                              // ABC-140: saved, not started
  await has(ui, /^this branch · ABC-103 tests/)
  await has(ui, /^Blocked/)
  await has(ui, '⎇ ABC-102')
  await has(ui, '⎇ ABC-111')
  await has(ui, 'No story folder for ABC-99, ABC-98')
  expect((await ui.find({ key: 'pick-ABC-110' }))?.props.label).toMatch(/^ABC-110  INV-8: Credit Notes Name/)
  expect(await ui.find({ key: 'pick-ABC-130' })).toBeUndefined()
  await hasNot(ui, /^Subtask/)
  await ui.press({ key: 'stories-closed' })
  expect(await ui.find({ key: 'pick-ABC-130' })).toBeDefined()
  await ui.press({ key: 'pick-ABC-110' })
  expect(shows(calls, 'ABC-110')).toBe(true)
  await has(ui, /^Subtask/)
  await has(ui, /· {2}picked$/)
})

test('picking the checked-out branch\'s own story follows the branch: no key is pinned', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await command($, 'ABC-110')
  const ui = await mount($)
  await has(ui, /· {2}picked$/)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-100' })
  expect(shows(calls, 'ABC-100')).toBe(true)
  await hasNot(ui, /· {2}picked$/)
})

test('a pick is kept for the session: a reload or a resume shows the picked story again; back to branch forgets it', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls } = stubs(on, { store: saved })
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })
  expect(saved.get('pick:s-own')).toBe('ABC-110')
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'follow-branch' })
  expect(saved.get('pick:s-own')).toBe('')
  expect(shows(calls, 'ABC-100')).toBe(true)
})

test('a pick names the session by /rename after its story\'s ticket number, else its key, and the repo; once per name', async ($, on) => {
  const NEXT_TO = FIXTURE.with({ siblings: ['acme-orders'] })            // a repo beside it: the name says invoices
  const { calls, clock, world } = stubs(on, { fake: NEXT_TO })
  const ui = await opened($)
  expect(calls.commands).toEqual([])                          // opening the board is no pick
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })
  await settle(clock, () => calls.commands.length > 0)
  expect(calls.commands).toEqual(['/rename INV-8-invoices'])           // "ABC-110 — INV-8: Credit Notes Name…"
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })
  await clock.advance(2000)
  expect(calls.commands).toEqual(['/rename INV-8-invoices'])           // the same story again: no second rename
  await command($, 'ABC-102')                                 // a subtask: its story's number
  await settle(clock, () => calls.commands.length > 1)
  expect(calls.commands.at(-1)).toBe('/rename INV-7-invoices')
  world.fake = NEXT_TO.edit(WORK, (t) => t.replace('# ABC-100 — INV-7: ', '# ABC-100 — '))
    .edit(STORY + '/ABC-100.xml', (t) => t.replaceAll('INV-7: ', ''))
  await command($, 'ABC-100')                                 // no ticket number in the title: the key
  await settle(clock, () => calls.commands.length > 2)
  expect(calls.commands).toEqual(['/rename INV-8-invoices', '/rename INV-7-invoices', '/rename ABC-100-invoices'])
})

test('a new start reads the kept pick once it knows which session it is', async ($, on) => {
  const saved = new Map<string, unknown>([['pick:s-own', 'ABC-110']])
  const { calls } = stubs(on, { store: saved })
  await start($)
  await command($)
  expect(shows(calls, 'ABC-110')).toBe(true)
  await command($, 'ABC-100')                                  // a key given later wins, and is kept
  expect(saved.get('pick:s-own')).toBe('ABC-100')
})

test('a story with no board keeps the pick and says why', async ($, on) => {
  const { calls, world } = stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  world.fake = FIXTURE.with({}, Object.fromEntries(ABC_110.map((p) => [p, null])))   // its exports gone meanwhile
  await ui.press({ key: 'pick-ABC-110' })
  expect(calls.toasts.at(-1)).toBe('ABC-110 has no story folder. Save the export with the jira-ticket skill.')
  expect(shows(calls, 'ABC-100')).toBe(true)                  // read again as before
  await has(ui, /^Stories/)
})

test('a key with no story folder opens the stories, and asks whether to start it', async ($, on) => {
  const { calls, clock } = stubs(on)
  const asked = answers(on, ['Cancel'])
  await start($)
  await command($, 'ABC-500')
  expect(calls.opened).toEqual(['ticketboard'])
  await settle(clock, () => asked.length > 0)
  expect(asked).toEqual([['Start the ticket workflow for ABC-500, which has no story folder yet?', ['Cancel', 'Start the workflow']]])
  expect(calls.commands).toEqual([])                          // cancelled: nothing starts
  const ui = await mount($)
  await has(ui, /^Stories/)
  await ui.press({ key: 'view-board' })
  await has(ui, /^ABC-100$/)
})

test('with no story on any branch, /ticketboard opens the stories, to pick or start one', async ($, on) => {
  const { calls } = stubs(on, { fake: FIXTURE.with({ head: 'main', local: ['main', 'feature/ABC-98'] }) })
  await start($)
  await command($)
  expect([calls.opened, calls.toasts]).toEqual([['ticketboard'], []])
  const ui = await mount($)
  await has(ui, /^Stories/)
  await has(ui, 'No story folder for ABC-98')
  expect(await ui.find({ key: 'view-board' })).toBeUndefined()   // no board to show
})

test('every stories row fits, the title keeps room, and back to branch shows only on a pick', () => {
  const stories: StoryRow[] = [...BOARD.stories, { key: 'ABC-1234', title: 'A very long title '.repeat(8), status: 'Ready to Test for a long time', kind: 'story',
    subtasks: 9, branches: ['feature/ABC-1234', 'feature/ABC-1235-a-very-long-suffix-for-a-follow-up', 'fix/ABC-1236'], sessions: ['one session with a long name', 'two'], this: false, shown: false, closed: false }]
  for (const columns of [60, 80, 95, 110, 140]) {
    const nodes = board({ ...BOARD, stories }, columns, [], '', { view: 'stories', showClosed: true })
    const [card, buttons] = nodes
    if (card?.k !== 'card' || buttons?.k !== 'row') throw new Error('no stories card')
    for (const r of card.rows) expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
    expect(rowWidth(buttons)).toBeLessThan(cardWidth(columns) + 1)
    const pick = card.rows.find((r) => r.key === 'st-ABC-1234')?.segs.find((x) => 'btn' in x)
    expect(pick && 'btn' in pick ? pick.btn.label.length : 0).toBeGreaterThan(10 + 19)
  }
  const keys = (b: BoardData) => {
    const last = board(b, 95, [], '', { view: 'stories' }).at(-1)
    return (last && last.k === 'row' ? last.segs : []).flatMap((x) => ('btn' in x ? [x.btn.key] : []))
  }
  expect(keys(BOARD)).toEqual(['view-board', 'refresh'])
  expect(keys({ ...BOARD, pinned: true })).toEqual(['view-board', 'follow-branch', 'refresh'])
})

// One key with branches in two repos (the reader reads every repo with a branch of the key)
const home102 = BOARD.subtasks.find((s) => s.key === 'ABC-102')!
const platform102: Subtask = { ...home102, id: 'ABC-102@platform', part: 'platform', repo: '/work/acme-platform', current: false, active: false,
  steps: home102.steps.map((st) => ({ ...st, fact: ({ 'Hand over': 'PR #360 into main · CI passed', Merged: '' } as Record<string, string>)[st.name] ?? st.fact })),
  prs: [{ ...home102.prs[0]!, number: 360, url: 'https://github.example/acme/acme-platform/pull/360', title: 'Schema half' }] }
const TWO_REPOS: BoardData = {
  ...BOARD,
  subtasks: [...BOARD.subtasks.map((s) => (s.key === 'ABC-102' ? { ...s, part: 'invoices' } : s)), platform102],
  stack: [...BOARD.stack, { repo: 'acme-platform', base: 'main', nodes: [{ branch: 'feature/ABC-102', number: 360,
    url: 'https://github.example/acme/acme-platform/pull/360', key: 'ABC-102', id: 'ABC-102@platform', mine: true, title: home102.title }] }],
}

test('a key in two repos: a row each, the repo before the title, each opens alone, every line fits', () => {
  fits(TWO_REPOS, ['ABC-102', 'ABC-102@platform'])
  const rows = allRows(board(TWO_REPOS, 95, ['ABC-102@platform']))
  const row = (key: string) => rows.find((r) => r.key === key)
  expect(rows.filter((r) => r.key.startsWith('sub-ABC-102')).map((r) => r.key)).toEqual(['sub-ABC-102', 'sub-ABC-102@platform'])
  expect(said(row('sub-ABC-102'))).toMatch(/^▎▸ ABC-102 +invoices Publish r/)
  expect(said(row('sub-ABC-102@platform'))).toMatch(/^ ▾ ABC-102 +platform Publish r/)
  expect(rows.some((r) => r.key === 'ABC-102@platform-Hand over')).toBe(true)
  expect(rows.some((r) => r.key === 'ABC-102-Hand over')).toBe(false)
  // the same branch name in two repos: two lines in the branches card, each with its own key
  const stack = rows.filter((r) => r.key.startsWith('stack-'))
  expect(stack.map((r) => r.key)).toContain('stack-acme-platform:feature/ABC-102')
  expect(new Set(stack.map((r) => r.key)).size).toBe(stack.length)
})

test('a press on the second repo\'s row opens that row only; its PR opens', async ($, on) => {
  // ABC-102 in invoices and platform: Where names both, and platform has its branch and PR #360
  const fake = FIXTURE.edit(WORK, (t) => t.replace('| ABC-102 | Publish revision from invoices.revision | dev.one | invoices |',
    '| ABC-102 | Publish revision from invoices.revision | dev.one | invoices, platform |')).with({
    refs: { ...FIXTURE.f.refs, 'acme-platform': ['feature/ABC-102', 'feature/ABC-101', 'main'] },
    repo_prs: { 'acme-platform': { ...FIXTURE.f.prs, 'feature/ABC-102': { number: 360, state: 'OPEN', baseRefName: 'main', title: '[ABC-102] Schema half',
      url: 'https://github.example/acme/acme-platform/pull/360' } } } })
  const { calls } = stubs(on, { fake })
  const ui = await opened($)
  await ui.press({ key: 'row-ABC-102@platform' })
  await ui.press({ key: 'pr-ABC-102@platform-360' })
  expect(opens(calls)).toEqual(['https://github.example/acme/acme-platform/pull/360'])
  await has(ui, 'PR #360 into main')
  await hasNot(ui, 'PR #152 into feature/ABC-99 · CI running')
})

test('a pick is seen at once: the pane says which story it opens while it reads', () => {
  const nodes = board(BOARD, 95, [], '', { opening: { key: 'ABC-110', title: 'INV-8: Credit Notes Name the Invoice They Correct' } })
  expect(nodes.map((n) => n.key)).toEqual(['opening'])
  const rows = allRows(nodes)
  expect(said(rows[0])).toBe(' Opening ABC-110  INV-8: Credit Notes Name the Invoice They Correct')
  expect(rows[0]!.segs[0]).toHaveProperty('paint')                         // a spinner: something runs
  expect(said(rows[1])).toBe('  Reading WORK.md, git and GitHub…')
  for (const columns of [80, 95, 140]) for (const r of allRows(board(BOARD, columns, [], '', { opening: { key: 'ABC-110', title: 'x'.repeat(200) } })))
    expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
})

test('a story with no branch asks first: Start runs the ticket-workflow skill and shows the story; Cancel does nothing', async ($, on) => {
  const { calls, clock } = stubs(on)
  const asked = answers(on, ['Cancel', 'Start the workflow'])
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-140' })
  await settle(clock, () => asked.length > 0)
  expect(asked[0]).toEqual(['Start the ticket workflow for ABC-140 (INV-9: Refund Notes Carry Their Reason)?',
    ['Cancel', 'Show the board only', 'Start the workflow']])
  await clock.advance(1000)
  expect([calls.commands, shows(calls, 'ABC-100')]).toEqual([[], true])   // cancelled: the board as it was
  await ui.press({ key: 'pick-ABC-140' })
  await settle(clock, () => calls.commands.some((c) => c.startsWith('/ticket-workflow')))
  await clock.advance(2000)
  expect(calls.commands).toEqual(['/rename INV-9-acme-invoices', '/ticket-workflow start ABC-140'])   // named first; the pick names it no more
  expect(shows(calls, 'ABC-140')).toBe(true)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })                    // a story with a branch opens at once, as before
  expect(asked.length).toBe(2)
  expect(shows(calls, 'ABC-110')).toBe(true)
})

test('a key typed in the Stories view asks first; with no story folder the pane says it starts until the export is there', async ($, on) => {
  const { calls, clock, world } = stubs(on)
  const asked = answers(on, ['Start the workflow'])
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.input({ key: 'start-key', text: 'abc-500' })
  await settle(clock, () => calls.commands.some((c) => c.startsWith('/ticket-workflow')))
  expect(asked.map(([q]) => q)).toEqual(['Start the ticket workflow for ABC-500, which has no story folder yet?'])
  expect(calls.commands).toEqual(['/rename ABC-500-acme-invoices', '/ticket-workflow start ABC-500'])   // the key, until its number is read
  await has(ui, 'Starting ')
  await has(ui, 'ABC-500')
  world.fake = FIXTURE.with({}, { '/fixture/tickets/acme-invoices/ABC-500/ABC-500.xml':                // step 1 saved the export
    '<rss version="0.92"><channel><item><title>[ABC-500] Late fees</title><key>ABC-500</key><summary>Late fees</summary><type>Story</type><status>To Do</status></item></channel></rss>' })
  await settle(clock, () => shows(calls, 'ABC-500'), 15000)
  expect(shows(calls, 'ABC-500')).toBe(true)
  await hasNot(ui, 'Starting ')
  await clock.advance(2000)
  expect(calls.commands.length).toBe(2)                       // "Late fees" has no number: the key stays its name
})

test('a session still named the old way, the bare number of its story, takes the name with the repo by itself, once', async ($, on) => {
  const own = (await FIXTURE.sessionsDir()) + '/101.json'
  const named = (name: string) => JSON.stringify({ ...JSON.parse(FIXTURE.fs[own]!), name })
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ siblings: ['acme-orders'] }, { [own]: named('INV-7') }) })
  await opened($)
  await settle(clock, () => calls.commands.length > 0)
  await clock.advance(3000)
  expect(calls.commands).toEqual(['/rename INV-7-invoices'])
})

test('so does a session named after another story of the repo, the one the board shows or not', async ($, on) => {
  const own = (await FIXTURE.sessionsDir()) + '/101.json'
  const named = (name: string) => JSON.stringify({ ...JSON.parse(FIXTURE.fs[own]!), name })
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ siblings: ['acme-orders'] }, { [own]: named('ABC-130') }) })   // no number: its key
  await opened($)
  await settle(clock, () => calls.commands.length > 0)
  expect(calls.commands).toEqual(['/rename ABC-130-invoices'])
})

test('a session with any other name keeps it until a story is picked', async ($, on) => {
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ siblings: ['acme-orders'] }) })   // named ABC-100: not what the board gave
  await opened($)
  await clock.advance(3000)
  expect(calls.commands).toEqual([])
})

test('a session on a branch with no ticket takes the repo too, without /ticketboard', async ($, on) => {
  const own = (await FIXTURE.sessionsDir()) + '/101.json'
  const named = (name: string) => JSON.stringify({ ...JSON.parse(FIXTURE.fs[own]!), name })
  const { calls, clock } = stubs(on, { fake: FIXTURE.with({ head: 'main', local: ['main'], siblings: ['acme-orders'] }, { [own]: named('INV-8') }) })
  await start($)
  await settle(clock, () => calls.commands.length > 0, 5000)
  expect([calls.commands, calls.opened]).toEqual([['/rename INV-8-invoices'], []])   // the pane stays closed
})


test('a typed /ticket-workflow KEY names the session as its prompt is sent, not after the turn; the pick names it no more', async ($, on) => {
  const { calls, clock } = stubs(on)
  on('classic.UserPromptSubmit', () => ({}))                    // what lies beneath: no settings hook
  const ui = await opened($)
  const title = async (prompt: string) => (await $.classic.UserPromptSubmit({ prompt })).sessionTitle
  expect(await title('let us work on ABC-110')).toBeUndefined()                         // only the skill's command
  expect(await title('/ticket-workflow ABC-102')).toBe('INV-7-acme-invoices')           // a subtask: its story's number
  expect(await title('/ticket-workflow start abc-500')).toBe('ABC-500-acme-invoices')   // no story folder: the key
  expect(await title('/ticket-workflow ABC-110')).toBe('INV-8-acme-invoices')
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })
  await clock.advance(2000)
  expect(calls.commands).toEqual([])
})
