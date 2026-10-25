// The lanes (hooks/lanes.ts): the runner's, the bug runner's and the tools', each its In flight card over its queue,
// drawn by one component (components/Lane.tsx) from the lane's definition; a made-up lane draws with no new component.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { GROUPS } from '../hooks/lanegroups.ts'
import { BUGS_LANE, BUILD_LANE, TOOLS_LANE, type LaneDef } from '../hooks/lanes.ts'
import { filled } from '../hooks/stages.ts'
import { journeyShape, nowAt } from '../hooks/journey.ts'
import { inside } from '../hooks/ui/Card.tsx'
import { lane, LaneFlight } from '../hooks/components/Lane.tsx'
import { place, type Node } from '../hooks/layout.ts'
import { Stack } from '../hooks/ui/layers.tsx'
import { BUGS_BUILDING, RUNNING, SHIPPING, TOOLS_BUILDING } from './fixtures.ts'
import { blocks, board, drawPart, find, findAll, fits, keyOf, labels, must, said, texts } from './kit.tsx'

const ALL: BoardData = { ...SHIPPING, bugs: BUGS_BUILDING, tools: TOOLS_BUILDING }
const LANES = [BUILD_LANE, BUGS_LANE, TOOLS_LANE]
const none = () => {}

// A card's lines by what they are, its lane's own keys taken off: "f-title" and "bf-title" are both "title"
// (its title line is "h"; the line with its runner's word is left out: the test below reads it)
const shapeOf = (card: Node, l: LaneDef) => blocks(card).map(keyOf).filter((k) => k !== l.keys.short + '-word')
  .map((k) => (k === l.keys.journey ? 'journey' : k === l.keys.card + '-h' ? 'h' : k.replace(l.keys.short + '-', '').replace('st-' + l.keys.stage, 'st-')))

const flight = (l: LaneDef, d: BoardData, width: number, wide: boolean) => drawPart(() =>
  LaneFlight({ lane: l, data: d, width, wide, watching: false, onWatch: none, onPause: none, onSession: none }))

test('the three lanes draw through one component: the board\'s cards are its drawing, the same lines in the same order', () => {
  for (const [cols, wide] of [[140, true], [95, false]] as const) {
    const b = board(ALL, cols, { tools: true })
    const shapes = LANES.map((l) => {
      const card = must(b, l.keys.card)
      const own = must(flight(l, ALL, Number(card.props?.width), wide), l.keys.card)
      expect([said(card), shapeOf(card, l)]).toEqual([said(own), shapeOf(own, l)])          // nothing else draws it
      return shapeOf(card, l).slice(0, 7)
    })
    expect(shapes).toEqual(LANES.map(() => ['h', 'title', 'meta', 'gap', 'now', 'journey', 'gap2']))   // a blank line around the bar
    const stages = LANES.map((l) => (wide ? blocks(must(b, l.keys.short + '-stages')) : blocks(must(b, l.keys.card)))
      .map(keyOf).filter((k) => k.startsWith('st-')).map((k) => k.replace('st-' + l.keys.stage, '')))
    expect(stages).toEqual(LANES.map((l) => l.stages.map((s) => s.name)))                     // the lane's stages, in its order
  }
})

test('each lane\'s words are its own: its title, its state, its Pause and its Watch', () => {
  const b = board(ALL, 140, { tools: true })
  expect(LANES.map((l) => said(must(b, l.keys.card + '-h')).trim())).toEqual(['▾ IN FLIGHT', '▾ IN FLIGHT', '▾ IN FLIGHT'])
  expect(LANES.map((l) => find(b, l.keys.short + '-word') && said(must(b, l.keys.short + '-word')))).toEqual([undefined, 'building',   // open: the state is a line of the body
    'work.md, built by the tools runner'])
  expect(LANES.map((l) => labels(b, l.keys.card + '-h'))).toEqual([['Pause', 'Session', 'Watch'], ['Pause', 'Watch'], ['Pause']])
  const unread = must(board({ ...RUNNING, bugs: null }, 95), 'bug-flight')                    // not read yet: no buttons
  expect(texts(unread).join('|')).toBe('▾ |IN FLIGHT|Not read yet.')
})

// A lane no runner has: three stages, its reader giving two of them
const DOCS: LaneDef = {
  title: 'Docs in flight', keys: { card: 'docs-flight', short: 'df', stage: 'docs-', journey: 'journey-docs' }, noun: 'doc',
  stages: [
    { key: 'write', name: 'Write', waits: 'in the queue', done: 'written', time: 'minutes', weight: 3 },
    { key: 'review', name: 'Review', waits: 'after the writing', done: 'read', time: 'minutes', weight: 2 },
    { key: 'publish', name: 'Publish', waits: 'after the review', done: 'out', time: 'none', weight: 1 },
  ],
  read: () => ({ flight: { item: 'The board\'s guide', stages: [
    { name: 'Write', state: 'done', value: '20', unit: 'min', detail: 'written', weight: 3 },
    { name: 'Review', state: 'running', value: '4', unit: 'min', detail: 'being read', weight: 2, fraction: 0.5 }] }, word: 'writing' }),
  edge: () => 'pulse', pause: 'queue', queue: { list: 'queue', title: 'Docs', empty: 'No docs queued.' }, done: { list: 'queueDone', lane: 'queue' },
  parked: { list: 'queueParked', lane: 'queue' },
}

const docs = (width: number, wide: boolean) => drawPart(() => Stack({ key: 'docs', width,
  children: lane({ lane: DOCS, data: RUNNING, width, wide, watching: false, onWatch: none, onPause: none, onSession: none, watchHere: !wide,
    list: { top: 0, selected: false, onScroll: none, pick: '4', onPick: none } }) }))

test('a made-up lane with three stages draws with no new component: three stage cards wide, three lines narrow', () => {
  const wide = docs(92, true)
  expect([said(must(wide, 'docs-flight-h')).trim(), said(must(wide, 'df-word'))]).toEqual(['▾ DOCS IN FLIGHT', 'writing'])
  expect(blocks(must(wide, 'df-stages')).map((c) => [keyOf(c), c.props?.width]))
    .toEqual([['st-docs-Write', 28], ['st-docs-Review', 28], ['st-docs-Publish', 28]])
  expect(texts(must(wide, 'st-docs-Publish')).join('|')).toBe('◌| Publish|–|after the review')   // from its definition
  expect(findAll(must(wide, 'st-docs-Review'), 'Raster')[0]?.props?.key).toBe('spin-docs-review')
  expect(texts(must(wide, 'queue')).slice(0, 2)).toEqual(['▾ ', 'DOCS'])                            // its queue under it
  const narrow = docs(80, false)
  expect(said(must(narrow, 'st-docs-Publish'))).toMatch(/^◌ Publish –\s+after the review$/)
  for (const [n, w] of [[wide, 92], [narrow, 80]] as const) fits(n, w)
})

test('the "now" word marks the fill\'s end on every lane\'s card; nothing running, the bar has its blank lines all the same', () => {
  for (const l of LANES) {
    const card = flight(l, ALL, 92, true)
    const shape = journeyShape(filled(l.stages, l.read(ALL)!.flight!.stages), inside(92))
    const at = nowAt(shape)!
    expect([said(must(card, l.keys.short + '-now')).indexOf('now') + 1, shape[at]!.role, shape[at + 1]!.role]).toEqual([at, 'fill', 'track'])
  }
  const still: LaneDef = { ...DOCS, read: () => ({ flight: { item: 'The board\'s guide', stages: [
    { name: 'Write', state: 'done', value: '20', unit: 'min', detail: 'written', weight: 3 }] }, word: 'between' }) }
  for (const wide of [true, false]) {
    expect(shapeOf(must(flight(still, RUNNING, 92, wide), 'docs-flight'), still).slice(0, 6)).toEqual(['h', 'title', 'meta', 'gap', 'journey', 'gap2'])
  }
})

test('a stage the lane does not list is drawn after its own, never lost', () => {
  const extra = { name: 'Proofread', state: 'running' as const, value: '2', unit: 'min', detail: 'a second look', weight: 1 }
  expect(filled(DOCS.stages, [extra]).map((x) => [x.name, x.state])).toEqual([['Write', 'waits'], ['Review', 'waits'], ['Publish', 'waits'],
    ['Proofread', 'running']])
})

test('a lane\'s queue sits right under its In flight card, as wide as it: each lane, wide and narrow', () => {
  for (const cols of [140, 95]) {
    const b = board(ALL, cols, { tools: true })
    for (const l of LANES) {
      const card = place(b, cols, l.keys.card)!
      const queue = place(b, cols, l.queue.list)!
      expect([l.queue.list, queue.top, queue.left, queue.width]).toEqual([l.queue.list, card.top + card.height, card.left, card.width])
    }
  }
})

test('the bug runner paused by you: its title says paused, not running', () => {
  // the maintainer, 2026-10-15, over "BUGS IN FLIGHT running" and "Paused by you since 01:06": "so running or paused"
  const idle = { ...BUGS_BUILDING, runner: { ...BUGS_BUILDING.runner, state: 'running' }, flight: null }
  expect(BUGS_LANE.read({ ...RUNNING, bugs: idle })?.word).toBe('running')
  for (const paused of [{ lane_pauses: { bugs: '01:06' } }, { pause: { by: 'you', since: '01:06' } }]) {
    const got = BUGS_LANE.read({ ...RUNNING, bugs: idle, ...paused } as BoardData)
    expect([got?.word, got?.tone]).toEqual(['paused', 'warning'])
  }
  const stopped = { ...idle, runner: { ...idle.runner, state: 'stopped' } }
  expect(BUGS_LANE.read({ ...RUNNING, bugs: stopped, lane_pauses: { bugs: '01:06' } })?.word).toBe('stopped')   // a stop says more
})

test("the build lane's last release is PR Watch's own, never a board's or the tools' commit", () => {
  // the board said "Last release Tools · 02:31" under a paused In flight (2026-10-15): the tools item that went live
  const tools = { tag: 'Tools', kind: 'tools' as const, time: '02:31', when: '02:31', titles: ['The watchdog counts lid-closed time'], at: 2, minutes: 1 }
  const board = { tag: 'Dev board 1.45.1', kind: 'devboard' as const, time: '02:30', when: '02:30', titles: ['x'], at: 1, minutes: 2 }
  const idle = BUILD_LANE.read({ ...RUNNING, flight: null, releases: [tools, board, ...(RUNNING.releases || [])] })?.idle || []
  const last = idle.find((s) => s.key === 'last')
  const seg = last?.segs[1]
  expect(seg && 't' in seg ? seg.t : undefined).toBe(RUNNING.releases![0]!.tag)
})

test('each lane heading has one empty row above it; the top group, with no heading, has none', () => {
  // the maintainer, 2026-10-25: "I'd put some space above heading titles" (the heading sat right under RELEASED's border)
  for (const cols of [95, 140]) {
    const b = board(ALL, cols, { tools: true })
    for (const g of GROUPS) {
      const group = place(b, cols, g.key)!
      const gap = place(b, cols, g.key + '-gap')!
      const head = place(b, cols, g.key + '-head')!
      expect([gap.height, gap.top + 1, head.top]).toEqual([1, group.top, group.top])         // one empty row, the group right under it
      expect(place(b, cols, g.key + '-box')!.top).toBe(head.top + head.height)           // its box starts under its top border
    }
    const released = place(b, cols, 'released')!
    expect(place(b, cols, GROUPS[0]!.key + '-gap')!.top).toBe(released.top + released.height)   // the gap follows the card, then the heading
    expect(blocks(b).map(keyOf).filter((k) => k.endsWith('-gap') && k.startsWith('group-'))).toEqual(GROUPS.map((g) => g.key + '-gap'))
  }
})

test('a lane is one round box: its words in the top border, its cards between the sides; folded, the two border lines', () => {
  for (const cols of [80, 140]) {
    const b = board(ALL, cols, { tools: true, folded: ['group-bugs'] })
    const head = place(b, cols, 'group-features-head')!
    expect(said(must(b, 'group-features-head')).startsWith('╭─ ▾ FEATURES')).toBe(true)
    expect(said(must(b, 'group-features-head')).endsWith('─╮')).toBe(true)
    expect(said(must(b, 'group-features-foot'))).toBe('╰' + '─'.repeat(cols - 2) + '╯')
    const box = place(b, cols, 'group-features-box')!
    const sides = (k: string) => findAll(must(b, k), 'Text').map(said)
    expect([box.top, sides('group-features-l-bar').length]).toEqual([head.top + head.height, box.height])   // a │ for each row
    expect(new Set(sides('group-features-l-bar'))).toEqual(new Set(['│ ']))
    expect(place(b, cols, 'group-features-in')!.width).toBe(cols - 4)                                       // 2 columns each side
    expect(blocks(must(b, 'group-bugs')).map(keyOf)).toEqual(['group-bugs-head', 'group-bugs-foot'])      // folded: two lines
  }
})
