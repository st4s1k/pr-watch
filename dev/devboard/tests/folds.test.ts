// A click on a card's title line folds the card to that line, another opens it (the maintainer, 2026-10-09: "I don't
// want show/hide I want to be able to click the header of any card and collapse it"): every card that folds, its mark,
// its words kept; a button's click never folds; the folds kept in the board's store, for a reload and a new session;
// a title whose border is scrolled away still folds; no Show or Hide is left; every card with a title line folds and
// shows its mark (the maintainer, 2026-10-13: "add an arrow before the cards title indicating that it's hidable").
import { expect, type Engine } from 'claude-code/testing'
import { test } from './test.ts'
import type { On } from 'claude-code'
import { FIRST_FOLDED, flip, folded, FOLDS, foldsOf, keptWith } from '../hooks/folds.ts'
import { isList } from '../hooks/lists.ts'
import { headAt } from '../hooks/headclick.ts'
import { GROUPS } from '../hooks/lanegroups.ts'
import { inFlow, place, type Node } from '../hooks/layout.ts'
import type { BoardData } from '../hooks/model.ts'
import { EVERY, LONG, PARKED, releases, RUST_QUEUED, STOPPED, STUCK, TOOLS_BUILDING, TOOLS_DONE, WATCHED, WITH_ERRORS } from './fixtures.ts'
import { board, click, clickTitle, drawBoard, edge, find, findAll, fits, isCard, must, opened, pane, pick, said, start, stubs, type View } from './kit.tsx'

// Every card on the board at once: both lanes, the tools' with their Done, Stuck, Errors, a session for each Watch card
// (Notifications come from the toasts)
const BUG_SESSION = { label: 'build', pid: '9002', minutes: 2, cost: 0.3, lane: 'bugs', steps: ['20:55 read   hooks/lanes.ts'] }
const ALL: BoardData = { ...WITH_ERRORS, queue: LONG.queue, stuck: STUCK, tools: { ...TOOLS_BUILDING, done: TOOLS_DONE },
  rust: RUST_QUEUED, done: { queue: TOOLS_DONE, bugs: TOOLS_DONE, testfix: TOOLS_DONE, rust: TOOLS_DONE }, parked: PARKED,
  sessions: { ...WATCHED.sessions!, runner: [...WATCHED.sessions!.runner, BUG_SESSION] } }

// $.store, kept in a plain object the test reads
function store(on: On, kept: Record<string, unknown>) {
  on('store.get', ($, e) => ({ value: kept[e.key] }) as never)
  on('store.set', ($, e) => {
    kept[e.key] = e.value
    return { value: undefined } as never
  })
  return kept
}

// The layer a click on a card's title line lands on: a list's title words have their own
const titleLayer = (card: string) => (isList(card) || ['runners', 'settings'].includes(card) ? card + '-title' : card)
type Ui = Awaited<ReturnType<typeof opened>>
// A card as drawn, the first thing in its block (Sessions' Log button and its room are keyed "log" too): its rows under
// its title line, none while folded; what it says
const cardOf = async (ui: Ui, card: string) => inFlow((await ui.find({ key: 'w-' + card })) as unknown as Node)[0]!
const rowsUnder = async (ui: Ui, card: string) => inFlow(await cardOf(ui, card)).length - 1
const shown = async (ui: Ui, card: string) => said(await cardOf(ui, card))

// The board open with every card on it: Notifications (the toasts' timer, of Stuck's rows), the log, the three Watch cards,
// the Tools lane
async function everyCard($: Engine, on: On) {
  const { clock } = stubs(on, [ALL], { still: true, ownStore: true })                            // no motion: the 30 s go fast
  const ui = await opened($, 140)
  await clock.advance(30000)
  for (const key of ['log', 'watch', 'watch-bugs', 'watch-testfix']) await ui.press({ key })
  await clickTitle(ui, 'group-tools-title')
  return ui
}

// A click on each card's title line folds it (one folded at first opens), its mark says so; another puts it back
async function foldEach(ui: Ui, cards: string[]) {
  for (const card of cards) {
    const first = FIRST_FOLDED.includes(card)
    expect([card, (await rowsUnder(ui, card)) > 0]).toEqual([card, !first])
    await clickTitle(ui, titleLayer(card))
    expect([card, (await rowsUnder(ui, card)) > 0]).toEqual([card, first])
    expect(await shown(ui, card)).toMatch(first ? /^▾ / : /^▸ [A-Z]/)            // ▸ folded, ▾ open, before its title
    await clickTitle(ui, titleLayer(card))
    expect([card, (await rowsUnder(ui, card)) > 0]).toEqual([card, !first])
  }
}

// the lanes have a test of their own, but are cards too (the last test); ALL's week is calm: Usage is "usage-calm" here
// (the other, "usage", has a test in usagefold.test.ts)
const CARDS = FOLDS.filter((c) => !c.startsWith('group-') && c !== 'usage')

test('a click on the title line of each lane\'s card folds it to that line, its words kept; another opens it', async ($, on) => {
  const ui = await everyCard($, on)
  await foldEach(ui, CARDS.slice(0, 6))                                          // Features' and Bugs' In flight, queue and Done
  expect(await shown(ui, 'queue')).toMatch(/^▾ QUEUE  10 waiting1–4 of 10/)   // open: the counts are on the title line, where it stands under it
  await clickTitle(ui, 'queue-title')
  expect(await shown(ui, 'queue')).toMatch(/^▸ QUEUE  10 waiting · next: Item 1/)   // folded, its title line says what it holds
})

test("a click on a lane's heading folds the lane to its heading and its rule, its words kept; another opens it", async ($, on) => {
  const ui = await everyCard($, on)                                              // the Tools lane opened
  const parts = async (g: string) => inFlow((await ui.find({ key: g })) as unknown as Node).length - 1   // under its title line
  for (const { key } of GROUPS) {
    expect([key, (await parts(key)) > 0]).toEqual([key, true])
    await clickTitle(ui, key + '-title')
    expect([key, await parts(key)]).toEqual([key, 0])
    expect(said((await ui.find({ key: key + '-h' })) as never)).toMatch(/^▸ [A-Z]/)       // ▸ folded, the words kept
    await clickTitle(ui, key + '-title')
    expect([key, (await parts(key)) > 0]).toEqual([key, true])
    expect(said((await ui.find({ key: key + '-h' })) as never)).toMatch(/^▾ [A-Z]/)
  }
})

test('a click on the title line of every other card folds it, or opens it when it was folded at first', async ($, on) => {
  await foldEach(await everyCard($, on), CARDS.slice(6))
})

test('a card\'s top border folds it too; a click lower on it, or on a button, never does', async ($, on) => {
  stubs(on, [ALL], { ownStore: true })
  const ui = await opened($, 140)
  await click(ui, 'flight', 0)                                                   // its top border
  expect(await rowsUnder(ui, 'flight')).toBe(0)
  await click(ui, 'flight', 0)
  await click(ui, 'flight', 2)                                                   // its first row under the title
  await click(ui, 'queue', 0)                                                    // a queue's rows: they select it
  expect(await edge(ui, 'queue')).toBe('#93a5ff')
  await click(ui, 'queue-edge', 3)                                               // its side, by its rows
  for (const key of ['pause-queue', 'watch', 'q-down', 'log']) await ui.press({ key })
  await pick(ui, 'rows-queue', '6')
  for (const card of ['flight', 'queue', 'released', 'log', 'sessions']) expect([card, (await rowsUnder(ui, card)) > 0]).toEqual([card, card !== 'sessions'])
  expect(await shown(ui, 'errors')).toMatch(/^▸ ERRORS/)
})

test('the folds are kept in the board\'s store at each click, and read back as a session starts', async ($, on) => {
  const kept = store(on, { folds: { flight: true, errors: false, banner: true, usage: 'yes' } })
  stubs(on, [ALL], { ownStore: true })
  const ui = await opened($, 140)
  expect([await rowsUnder(ui, 'flight'), (await rowsUnder(ui, 'errors')) > 0]).toEqual([0, true])   // kept; the rest as at first
  expect(await rowsUnder(ui, 'sessions')).toBe(0)
  await clickTitle(ui, 'released-title')
  kept.folds = { ...(kept.folds as object), usage: true }                         // another session's click meanwhile
  await clickTitle(ui, 'flight')
  expect(kept.folds).toEqual({ flight: false, errors: false, released: true, usage: true })   // each click writes its own card
  kept.folds = { sessions: false }
  await start($)                                                                 // a reload, or a new session: drawn at once
  expect([(await rowsUnder(ui, 'sessions')) > 0, (await rowsUnder(ui, 'released')) > 0]).toEqual([true, true])
})

test('Log shows the runner log open, even after it was folded; with no store a click still folds', async ($, on) => {
  stubs(on, [ALL], { ownStore: true })                                           // no store: every write fails
  const ui = await opened($, 140)
  await ui.press({ key: 'log' })
  await clickTitle(ui, 'log')
  expect(await rowsUnder(ui, 'log')).toBe(0)
  await ui.press({ key: 'log' })                                                 // closed
  await ui.press({ key: 'log' })                                                 // open again: its rows
  expect(await rowsUnder(ui, 'log')).toBeGreaterThan(0)
})

test('the pane scrolled: a click on the first row of a card whose border is above the window folds it', async ($, on) => {
  const top = place(board(ALL, 140, { folded: ['usage-calm'] }), 140, 'w-flight')!.top + 1 + 1              // the pane's room above, its border
  stubs(on, [ALL], { ownStore: true })
  await start($)
  await $.command.run({ command: 'devboard', args: '' } as never)
  const p = pane(140)
  const ui = (await $.ui.mount({ ...p, props: { ...p.props, scroll: { offset: top, bodyRows: 55 } }, surface: 'terminal' } as never)) as Ui
  await click(ui, 'flight', 0)
  expect(await rowsUnder(ui, 'flight')).toBe(0)
  await click(ui, 'flight', 1)                                                   // its first row under the title: no fold
  expect(await rowsUnder(ui, 'flight')).toBe(0)
})

test('the folds: which cards fold, folded at first, a flip, what is kept', () => {
  expect(FOLDS).toEqual(['group-features', 'group-bugs', 'group-tests', 'group-tools', 'group-rust', 'flight', 'queue', 'queueDone', 'queueParked', 'bug-flight', 'bugs',
    'bugsDone', 'bugsParked', 'test-flight', 'testfix', 'testfixDone', 'testfixParked', 'tools-flight', 'tools', 'done', 'toolsParked',
    'rust-flight', 'rust', 'rustDone', 'rustParked', 'watch-card', 'watch-card-bugs', 'watch-card-testfix', 'runners',
    'now', 'settings', 'usage', 'usage-calm', 'released', 'waiting', 'stuck', 'errors', 'notify', 'sessions', 'log'])
  expect(FOLDS.filter((c) => folded({}, c))).toEqual(['group-tools', 'usage-calm', 'errors', 'notify', 'sessions'])
  expect([folded({ errors: false }, 'errors'), folded({ flight: true }, 'flight'), folded({ banner: true }, 'banner')]).toEqual([false, true, false])
  expect([flip({}, 'errors'), flip({}, 'flight'), flip({ flight: true }, 'flight')]).toEqual([{ errors: false }, { flight: true }, { flight: false }])
  expect([foldsOf(null), foldsOf([true]), foldsOf('x'), foldsOf({ flight: true, usage: 1, banner: false, queue: false })])
    .toEqual([{}, {}, {}, { flight: true, queue: false }])
  expect([keptWith({ usage: true, x: 1 }, 'flight', { flight: true, queue: true }), keptWith(undefined, 'errors', {})])
    .toEqual([{ usage: true, flight: true }, { errors: true }])
})

test('which card a click folds: its top border and title line, wherever the pane is scrolled; nothing else', () => {
  const b = board(ALL, 140, { log: true, tools: true, watch: true })
  const top = place(b, 140, 'w-flight')!.top
  expect([headAt(b, 'flight', 0, 0), headAt(b, 'flight', 1, 0), headAt(b, 'flight', 2, 0)]).toEqual(['flight', 'flight', null])
  expect(headAt(b, 'flight', 0, top + 1)).toBe('flight')                         // its border scrolled away: the layer starts at its title
  expect(headAt(b, 'flight', 0, top + 2)).toBeNull()                             // its title scrolled away too
  expect([headAt(b, 'queue', 0, 0), headAt(b, 'queue', 1, 0)]).toEqual([null, null])   // a queue's rows
  expect([headAt(b, 'queue-title', 0, 0), headAt(b, 'queue-edge', 1, 0), headAt(b, 'queue-edge', 2, 0)]).toEqual(['queue', 'queue', null])
  expect([headAt(b, 'group-tools-title', 0, 0), headAt(b, 'group-tools-edge', 0, 0)]).toEqual(['group-tools', 'group-tools'])   // a lane is a card: its edge layer folds it too
  expect([headAt(b, 'released-title', 0, 0), headAt(b, 'done-title', 0, 0), headAt(b, 'watch-card', 1, 0)]).toEqual(['released', 'done', 'watch-card'])
  for (const layer of ['head', 'states', 'banner', 'released', 'bg-main', 'bg-root', 'nothing']) expect([layer, headAt(b, layer, 1, 0)]).toEqual([layer, null])
  const calm = board({ ...ALL, stuck: [] }, 95)                                 // narrow and calm: Stuck is a line; Usage a card
  expect([headAt(calm, 'usage-calm', 0, 0), headAt(calm, 'stuck', 0, 0)]).toEqual(['usage-calm', null])
})

test('folded: the title line alone, its dropdown kept, no ▲ ▼; nothing in it moves; every line fits', () => {
  const many = { ...ALL, releases: releases(30) }
  const scrolls = (tree: Node) => findAll(tree, 'Button').map((b) => String(b.props?.key)).filter((k) => ['q-up', 'q-down', 'r-up', 'r-down'].includes(k))
  expect(scrolls(board(many, 140))).toEqual(['r-up', 'r-down', 'q-up', 'q-down'])
  expect(drawBoard(many, 140).moving.map((m) => m.key)).toContain('journey')
  const { tree, moving } = drawBoard(many, 140, { folded: ['queue', 'flight', 'released'] })
  expect(inFlow(must(tree, 'queue')).length).toBe(1)
  expect(said(must(tree, 'queue-h'))).toMatch(/^▸ QUEUE  10 waiting/)
  expect(find(tree, 'rows-queue')).toBeDefined()
  expect(said(must(tree, 'released-h'))).toMatch(/^▸ RELEASED  1 new · v1\.72\.3/)
  expect(scrolls(tree)).toEqual([])                                              // no ▲ ▼: Released's neither
  expect(moving.map((m) => m.key)).not.toContain('journey')                     // the In flight card's bar: made, not drawn
  expect(said(must(tree, 'flight-h'))).toMatch(/^▸ IN FLIGHT/)
  const tools = { ...STOPPED, tools: TOOLS_BUILDING }                           // only the tools' In flight would pulse
  expect([drawBoard(tools, 140, { tools: true }).pulsing, drawBoard(tools, 140).pulsing]).toEqual([true, false])   // folded: no redraws
  for (const cols of [60, 80, 140]) fits(board(ALL, cols, { folded: [...FOLDS] }), cols)
})

test('no Show or Hide is left: every button the board draws, in every state, every card open or folded', () => {
  const opens = [{}, { sessions: true, notify: true, errors: true, tools: true, log: true, watch: true, watchBugs: true, watchTests: true },
    { folded: [...FOLDS] }]
  const words = [...EVERY, ALL, WATCHED].flatMap((d) => opens.flatMap((ui) => [80, 140].flatMap((cols) =>
    findAll(board(d, cols, ui), 'Button').map((b) => String(b.props?.label)))))
  expect(words.length).toBeGreaterThan(100)
  expect(words.filter((w) => /\b(Show|Hide)\b/.test(w))).toEqual([])
})

// Every card the board draws, but the banners (no title line) and the stage boxes inside an In flight card
const cardsIn = (tree: Node) => findAll(tree, 'Box').filter((n) => isCard(n) && !/^(st-|banner$)/.test(String(n.props?.key)))

test('every card with a title line folds and shows ▾ open or ▸ folded right before its title, in every state', () => {
  const notes = [{ key: 'release:v1.78.0', text: 'Released v1.78.0', at: 1000 }]
  const open: View = { sessions: true, notify: true, errors: true, tools: true, log: true, watch: true, watchBugs: true, watchTests: true, notes }
  const passes: [View, string][] = [[open, '▾ '], [{ notes, folded: [...FOLDS] }, '▸ ']]
  const seen = new Set<string>()
  for (const d of [...EVERY, ALL, WATCHED]) for (const cols of [80, 140]) {
    for (const [ui, mark] of passes) {
      const tree = board(d, cols, ui)
      for (const card of cardsIn(tree)) {
        const key = String(card.props?.key)
        seen.add(key)
        expect([key, FOLDS.includes(key), said(inFlow(card)[0]).slice(0, 2)]).toEqual([key, true, mark])
      }
      for (const { key } of GROUPS) expect([key, said(must(tree, key + '-h')).slice(0, 2)]).toEqual([key, mark])   // each lane's heading too
    }
  }
  expect([...seen].sort()).toEqual(FOLDS.slice().sort())                                 // each card that folds was drawn
})
