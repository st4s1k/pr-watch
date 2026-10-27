// An item built in parts: the In flight card says which part and what it does (while it builds, from the item's own
// file in dev/queue/; once handed to its check, from its commit's title), the Queue says how many parts and how many
// shipped; an item with no parts as before. Made-up item files and git answers only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Building } from '../hooks/model.ts'
import { flight, type FlightInput } from '../hooks/reader/flight.ts'
import { headOf, partsIn } from '../hooks/reader/parts.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { queue } from '../hooks/reader/queue.ts'
import { shipping } from '../hooks/reader/shipping.ts'
import { fakeIo, TOOLS } from './world.ts'

const NOW = new Date(2026, 9, 8, 23, 0)
const TITLE = 'One look across the app: each section one surface, PRs as rows, slim switches.'
const HEAD = 'One look across the app'
const Q = TOOLS + '/queue/'
// The item's file: built in five parts, <built> of them built, <next> what its next part does
const item = (built: number, next: string) => '**' + TITLE + '** *(L · polish)* The maintainer (2026-10-08): "I\'d go with A".\n'
  + '   Built in five parts, in the spec\'s order.' + (built ? ' Part ' + built + ' built 2026-10-08: the fonts, the look\'s shades.\n' : '\n')
  + '   Next, part ' + (built + 1) + ': ' + next + '\n   Then the rest of the parts, one by one.\n'
const ITEM = item(1, "the main page's rows, Reviewing now, the header row and the side column (headings inside their surfaces, the − 1 +\n"
  + '   stepper).')
const OTHER = '**Another item.** *(S · bug)* Text.\n'
const files = (text: string, more: Record<string, string> = {}, lane = 'app') =>
  ({ [Q + lane + '/one-look.item']: text, [Q + 'app/other.item']: OTHER, ...more })
const PART_2 = "One look across the app, part 2 of 5: the main page's rows, Reviewing now, the header row and the side column"

type Subjects = string | Record<string, string>
// git as the reader asks it: <subject> the commit's title (or each commit's, by its sha), <released> the subjects in the newest release
function git(subject: Subjects = '', released = '') {
  return (argv: string[]) => {
    if (argv.some((a) => a.startsWith('--grep='))) return released
    if (argv.includes('--format=%s')) return typeof subject === 'string' ? subject : subject[argv[argv.length - 1]!] ?? ''
    if (argv.includes('--sort=-v:refname')) return 'v1.122.4\nv1.122.3\n'
    return ''
  }
}
const io = (files: Record<string, string>, subject: Subjects = '', released = '') => fakeIo({ now: NOW, files, runs: git(subject, released) })
const input = (more: Partial<FlightInput>): FlightInput =>
  ({ testing: null, building: null, ship: null, rerunning: null, releasing: null, waiting: null, runner: { running: true }, ...more })
const building = (item: string): Building => ({ item, minutes: 10, seconds: 600, note: '', label: 'build', cost: 1.5, expected: 30 })

test('while part 2 builds: the title before its colon, the part of how many, and what it does, from its file', async () => {
  const w = io(files(ITEM))
  expect((await flight(w, [], input({ building: building(TITLE) })))?.item).toBe(PART_2)
})

test("the item's own \"Next, part N:\" names the part; one already built is never the next", async () => {
  const w = io(files(item(3, "Settings and dialogs, the opened My PRs row's words (its state sentence).")))
  expect((await flight(w, [], input({ building: building(TITLE) })))?.item)
    .toBe("One look across the app, part 4 of 5: Settings and dialogs, the opened My PRs row's words")
  const old = io(files(item(3, 'an older part.').replace('Next, part 4', 'Next, part 2')))
  expect((await flight(old, [], input({ building: building(TITLE) })))?.item).toBe('One look across the app, part 4 of 5')
})

const SHIPPED = [
  '2026-10-08 21:53 start: ' + TITLE + ' (while the item before is tested)',
  '2026-10-08 22:44   build session: READY abc1234def ' + TITLE + ' · 13.10 M units since 2026-10-08T18:53:54Z (654 replies)',
  '2026-10-08 22:44   abc1234 parses (the tests job tests its release)',
  '2026-10-08 22:46   pushed abc1234 to main',
]
const PART_1 = 'One look across the app, part 1: new fonts, smaller switches, plain tabs and flat cards'

test('part 1 at Release says its own number, as its commit does; part 2, building beside it, says its own', async () => {
  const w = io(files(item(1, "the main page's rows, Reviewing now, the header row and the side column.")), PART_1)
  const releasing = { version: 'v1.122.4', minutes: 2, seconds: 120 }
  const s = await shipping(w, SHIPPED, '', releasing)
  const f = await flight(w, SHIPPED, input({ ship: s, releasing, building: building(TITLE) }))
  expect(f?.item).toBe('One look across the app, part 1 of 5: new fonts, smaller switches, plain tabs and flat cards')
  expect(f?.stages.map((x) => [x.name, x.state])).toEqual([['Build', 'done'], ['Check', 'done'], ['Push', 'done'], ['Release', 'running']])
  expect(f?.next?.item).toBe(PART_2)
})

test('the last part takes the item out (its file is in done/): its total from that file', async () => {
  const w = io({ [Q + 'done/app/one-look.item']: item(4, 'the other panels.'), [Q + 'app/other.item']: OTHER },
    'One look across the app, part 5: the other panels')
  const f = await flight(w, SHIPPED, input({ ship: await shipping(w, SHIPPED, '', null) }))
  expect(f?.item).toBe('One look across the app, part 5 of 5: the other panels')
})

test('the item built and waiting to ship says its part, from its commit; the next one held, from its file', async () => {
  const ready = '2026-10-08 23:30   build session: READY def5678abc ' + TITLE + ' · 9.00 M units since 2026-10-08T18:53:54Z (300 replies)'
  const log = [...SHIPPED.slice(0, 3), ready]
  const w = io(files(ITEM), { abc1234: PART_1, def5678abc: 'One look across the app, part 2: PRs as rows, a bigger Reviewing now' })
  const built = await flight(w, log, input({ ship: await shipping(w, log, '', null), waiting: TITLE }))
  expect(built?.next).toEqual({ state: 'built', item: 'One look across the app, part 2 of 5: PRs as rows, a bigger Reviewing now' })
  const h = io(files(item(2, 'My PRs with its opened row.')), PART_1)
  const held = await flight(h, SHIPPED, input({ ship: await shipping(h, SHIPPED, '', null), runner: { running: false },
    queue: { next: [{ title: TITLE.slice(0, -1) }] } }))
  expect(held?.next).toEqual({ state: 'held', item: 'One look across the app, part 3 of 5: My PRs with its opened row' })
})

const MOVE_A = 'Move-out: health into a plugin.'
const MOVE_B = 'Move-out: reviews into a plugin.'
const MOVES = {
  [Q + 'app/move-a.item']: '**' + MOVE_A + '** *(L · feature)* Text.\n',
  [Q + 'app/move-b.item']: '**' + MOVE_B + '** *(L · feature)* Built in three parts. Part 1 built\n   2026-10-09: its api. Next, part 2: reviews hooks.\n',
}

test('items that share the words before their colon: only the one in parts says so, with its own parts shipped', async () => {
  const released = ['Move-out, part 1: reviews api', 'Move-out, part 3: health docs', 'Move-out, part 2: health hooks',
    'Move-out, part 1: health api'].join('\n')                                   // newest first: health's three, then reviews' first
  const w = io(MOVES, '', released)
  expect((await queue(w, filesOf(w), null, null)).next.map((i) => i.parts)).toEqual([undefined, { total: 3, shipped: 1 }])
  expect((await flight(w, [], input({ building: building(MOVE_B) })))?.item).toBe('Move-out, part 2 of 3: reviews hooks')
  expect((await flight(w, [], input({ building: building(MOVE_A) })))?.item).toBe('Move-out: health into a plugin')
  const before = io(MOVES, '', released.split('\n').slice(1).join('\n'))        // only health's parts released yet
  expect((await queue(before, filesOf(before), null, null)).next[1]?.parts).toEqual({ total: 3, shipped: 0 })
})

test('an item with no parts keeps its title, building or shipped', async () => {
  const w = io({ [Q + 'app/other.item']: OTHER }, 'Another item. With its story.')
  expect((await flight(w, [], input({ building: building('Another item.') })))?.item).toBe('Another item')
  expect((await flight(w, SHIPPED, input({ ship: await shipping(w, SHIPPED, '', null) })))?.item).toBe(TITLE.slice(0, -1))
  const first = io({ [Q + 'app/one-look.item']: '**' + TITLE + '** *(L · polish)* Text.\n' })      // part 1 builds: not split yet
  expect((await flight(first, [], input({ building: building(TITLE) })))?.item).toBe(TITLE.slice(0, -1))
})

test('the Queue: "5 parts · 1 shipped" from its file and the released commits that name a part', async () => {
  const released = [PART_1, PART_1, 'Other item, part 3: x', 'One look across the app, at last'].join('\n')   // part 1, twice
  const w = io(files(ITEM), '', released)
  const q = await queue(w, filesOf(w), TITLE, null)
  expect(q.next.map((i) => [i.title, i.building, i.parts])).toEqual([[TITLE.slice(0, -1), true, { total: 5, shipped: 1 }],
    ['Another item', false, undefined]])
  const none = io(files(ITEM))
  expect((await queue(none, filesOf(none), null, null)).next.find((i) => i.size === 'L')?.parts).toEqual({ total: 5, shipped: 0 })
})

test('how many parts, in words or digits; the title before its colon', () => {
  expect(partsIn(ITEM.replace('five', '3'), TITLE)?.total).toBe(3)
  expect(partsIn(ITEM.replace('five', 'twelve'), TITLE)?.total).toBe(12)
  expect(partsIn(OTHER, TITLE)).toBeUndefined()                                  // not in this text
  expect(partsIn(OTHER, 'Another item')).toBeNull()                              // there, not in parts
  expect([headOf(TITLE), headOf('No colon here.')]).toEqual([HEAD, 'No colon here'])
})

test('the item that ships is never also "built, next to ship": a waiting READY of the same commit is no next', async () => {
  const log = SHIPPED.slice(0, 3)                                                   // built, still shipping
  const w = io(files(ITEM), PART_1)
  const f = await flight(w, log, input({ ship: await shipping(w, log, '', null), waiting: TITLE }))
  expect(f?.next).toBeNull()
})

test("the building item finds its tag in its file, though it moved to done/ with its last part", async () => {
  const w = io({ [Q + 'done/app/one-look.item']: item(4, 'x.'), [Q + 'app/other.item']: OTHER })
  const b = await queue(w, filesOf(w), TITLE, null)
  expect(b.next.map((i) => [i.title, i.size, i.building])).toEqual([[TITLE.slice(0, -1), 'L', true], ['Another item', 'S', false]])
})
