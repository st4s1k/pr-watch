// Every card on the board is one Card that owns its title line and its fold: folded, the title line says the card's
// status (a lane: its runner's state; a list: its counts and the next item; Errors: what was handled ...); open, it
// says none, the card's body does (the maintainer, 2026-10-16: the title line of a folded card tells what is inside).
// Open-only buttons (▲ ▼, Clear done, Notifications' Mark all as seen) are gone while folded; Pause, Watch, Log, a
// dropdown and a Done's Mark all seen stay
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { FOLDS } from '../hooks/folds.ts'
import { isList } from '../hooks/lists.ts'
import { inFlow, type Node } from '../hooks/layout.ts'
import type { BoardData } from '../hooks/model.ts'
import { weekTone } from '../hooks/usagebar.ts'
import { paceWords } from '../hooks/components/Usage.tsx'
import { JOB_OFF, LONG, PARKED, RUNNING, RUST_QUEUED, STUCK, TOOLS_BUILDING, TOOLS_DONE, TOOLS_HELD, WATCHED, WITH_BACK, WITH_ERRORS } from './fixtures.ts'
import { board, findAll, isCard, must, runs, said, type View } from './kit.tsx'

const BUG_SESSION = { label: 'build', pid: '9002', minutes: 2, cost: 0.3, lane: 'bugs', steps: ['20:55 read   hooks/lanes.ts'] }
const ALL: BoardData = { ...WITH_BACK, queue: LONG.queue, stuck: STUCK, tools: { ...TOOLS_BUILDING, done: TOOLS_DONE },
  rust: RUST_QUEUED, done: { queue: TOOLS_DONE, bugs: TOOLS_DONE, testfix: TOOLS_DONE, rust: TOOLS_DONE }, done_seen: { queue: '11:42' }, parked: PARKED,
  sessions: { ...WATCHED.sessions!, runner: [...WATCHED.sessions!.runner, BUG_SESSION] } }
const notes = [{ key: 'release:v1.78.0', text: 'Released v1.78.0', at: 1000 }]
const OPEN: View = { sessions: true, notify: true, errors: true, tools: true, log: true, watch: true, watchBugs: true, watchTests: true, notes }
const PARENTS = ['runners']                                                      // it holds other cards: kept open, so those are drawn
// the lanes' headings stay open too
const SHUT: View = { notes, folded: FOLDS.filter((c) => !PARENTS.includes(c) && !c.startsWith('group-')), tools: true, log: true, watch: true,
  watchBugs: true, watchTests: true }

// Every card the board draws, by its key, but the banners and the stage boxes inside an In flight card
const cards = (tree: Node) => Object.fromEntries(findAll(tree, 'Box').filter((n) => isCard(n) && !/^(st-|banner$)/.test(String(n.props?.key)))
  .map((n) => [String(n.props?.key), n]))
const title = (card: Node) => said(inFlow(card)[0])

// What each card says folded: its title, then a word of its status (Now, Runners and Settings have none)
const SAYS: Record<string, [string, RegExp | null]> = {
  flight: ['IN FLIGHT', /\S/], queue: ['QUEUE', /building|waiting/], 'bug-flight': ['IN FLIGHT', /\S/], bugs: ['QUEUE', /\S/],
  'test-flight': ['IN FLIGHT', /\S/], testfix: ['QUEUE', /\S/],
  'tools-flight': ['IN FLIGHT', /\S/], tools: ['QUEUE', /\S/], 'rust-flight': ['IN FLIGHT', /\S/], rust: ['QUEUE', /\S/], 'watch-card': ['WATCH · RUNNER', /session|no Claude/], 'watch-card-bugs': ['WATCH · BUG RUNNER', /session|no Claude/],
  'watch-card-testfix': ['WATCH · TESTS RUNNER', /session|no Claude/],
  done: ['DONE', /today/], queueDone: ['DONE', /3 since you last marked/], bugsDone: ['DONE', /3 today/], testfixDone: ['DONE', /\S/], rustDone: ['DONE', /\S/],
  queueParked: ['PARKED', /6/], bugsParked: ['PARKED', /6/], testfixParked: ['PARKED', /6/], toolsParked: ['PARKED', /6/], rustParked: ['PARKED', /6/],
  runners: ['RUNNERS', null], now: ['NOW', null], settings: ['SETTINGS', null],
  'usage-calm': ['USAGE', /%/], released: ['RELEASED', /\S/], waiting: ['WAITING ON THE SIDE', /Inbox|Parked|nothing waits/], stuck: ['STUCK', /\S/],
  errors: ['ERRORS', /came back|handled today|in progress/], notify: ['NOTIFICATIONS', /1 new/], sessions: ['SESSIONS', /busy/],
  log: ['RUNNER LOG', /\S/],
}

test('folded, every card\'s title line says its status, and nothing is drawn under it', () => {
  for (const cols of [140]) {                                                      // every card is a card
    const drawn = cards(board(ALL, cols, SHUT))
    for (const [key, [name, status]] of Object.entries(SAYS)) {
      const card = drawn[key]
      expect([cols, key, !!card]).toEqual([cols, key, true])                      // none skipped
      const line = title(card!)
      if (!PARENTS.includes(key)) expect([cols, key, inFlow(card!).length]).toEqual([cols, key, 1])
      expect([cols, key, line.startsWith((PARENTS.includes(key) ? '▾ ' : '▸ ') + name)]).toEqual([cols, key, true])
      if (status && !PARENTS.includes(key)) expect([cols, key, line.slice(2 + name.length), status.test(line.slice(2 + name.length))]).toEqual([cols, key, expect.any(String), true])
    }
  }
})

// A list says what it holds on its open title line too (the maintainer, 2026-10-25); the other cards, in their bodies
test('open, the title line is the mark and the title, and a list\'s counts; the other cards\' status is in their bodies', () => {
  const drawn = cards(board(ALL, 140, OPEN))
  expect(Object.keys(drawn).length).toBeGreaterThan(15)
  for (const [key, card] of Object.entries(drawn).filter(([k]) => !k.startsWith('group-'))) {
    const line = title(card).replace(/^▾ /, '')
    const name = SAYS[key]![0]
    expect([key, title(card).startsWith('▾ ' + name)]).toEqual([key, true])
    const rest = line.slice(name.length).replace(/\s*(\d+|all) ▾\s*(\[.*)?$/, '').trim()   // a dropdown's face and the buttons may follow
    expect([key, isList(key) || rest === '']).toEqual([key, true])
  }
})

test('the status keeps its tone: pace, a tests job that is off, an error that came back', () => {
  const tone = (card: Node, words: string) => runs(inFlow(card)[0]).find(([t]) => String(t).includes(words))?.[1]
  const d = { ...ALL, tests_job: JOB_OFF, usage: { ...ALL.usage!, pace: '7 % ahead', calendar: 20, week: 27, gate_points: 5 } }
  const tree = board(d, 140, SHUT)
  const drawn = cards(tree)
  expect(tone(drawn.usage!, paceWords(d.usage))).toBe(weekTone(d.usage))
  expect(runs(must(board(d, 140), 'tsf-job')).find(([t]) => String(t).includes('not running'))?.[1]).toBe('warning')   // the Tests In flight's first line
  expect(tone(drawn.errors!, 'came back')).toBe('error')
})

test('a paused tools build says "paused · N min built" folded, in amber', () => {
  const d = { ...ALL, tools: { ...ALL.tools!, flight: { ...ALL.tools!.flight!, built: 22 } } }
  const head = must(board(d, 140, { ...SHUT, folded: [...SHUT.folded!, 'group-tools'] }), 'group-tools-h')     // the Tools heading
  expect(said(head)).toContain('paused · 22 min built')
  expect(said(head)).not.toContain('since')
  expect(runs(head).find(([t]) => String(t).includes('paused'))?.[1]).toBe('warning')
  expect(title(cards(board(d, 140, SHUT))['tools-flight']!)).toContain('paused · 22 min built')
})

test('open-only buttons are gone while folded; Pause, Watch, Log, a dropdown and Mark all seen stay', () => {
  const buttons = (view: View) => {
    const tree = board(ALL, 140, view)
    return (key: string) => findAll(must(tree, 'w-' + key), 'Button').map((b) => String(b.props?.label))   // a block lifts them out of the card
  }
  const [open, shut] = [buttons(OPEN), buttons(SHUT)]
  expect([open('errors'), open('notify')]).toEqual([expect.arrayContaining(['Clear done']), expect.arrayContaining(['Mark all as seen'])])
  expect(open('queue')).toEqual(expect.arrayContaining(['▲', '▼']))
  expect([shut('errors'), shut('notify')]).toEqual([[], []])
  expect(shut('queue')).not.toContain('▲')
  expect(shut('queue')).not.toContain('▼')
  expect(shut('flight')).toEqual(expect.arrayContaining(['Pause', 'Watch']))
  expect(shut('sessions')).toContain('Log')
  expect(shut('queue').length).toBeGreaterThan(0)                                // the rows dropdown stays
  expect([shut('queueDone'), shut('done')]).toEqual([expect.arrayContaining(['Mark all seen']), expect.arrayContaining(['Mark all seen'])])
})

test('a folded lane says its state: idle, an item held, an item running; never a blank or a stray dot', () => {
  const line = (d: BoardData, card: string) => title(cards(board(d, 140, { folded: [card], tools: true }))[card]!)
  expect(line({ ...RUNNING, flight: null }, 'flight')).toMatch(/^▸ IN FLIGHT  \S/)
  const held = line({ ...RUNNING, tools: TOOLS_HELD }, 'tools-flight')
  expect(held).toMatch(/^▸ IN FLIGHT  .*waits to merge/)
  expect(held).not.toMatch(/ {2}·/)
  expect(line({ ...RUNNING, tools: { ...TOOLS_HELD, flight: null } }, 'tools-flight')).toMatch(/^▸ IN FLIGHT  \S/)
  expect(line(ALL, 'flight')).toMatch(/^▸ IN FLIGHT +Release \d/)       // the spinner is painted: no text
})
