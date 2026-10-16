// An item built in parts: the In flight card says which part and what it does (while it builds, from the WORK.md its
// build folder builds on; once handed to its check, from its commit's title), the Queue says how many parts and how
// many shipped; an item with no parts as before. Made-up WORK.md texts and git answers only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Building } from '../hooks/model.ts'
import { flight, type FlightInput } from '../hooks/reader/flight.ts'
import { headOf, partsIn } from '../hooks/reader/parts.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { queue } from '../hooks/reader/queue.ts'
import { shipping } from '../hooks/reader/shipping.ts'
import { fakeIo, WORK } from './world.ts'

const NOW = new Date(2026, 9, 8, 23, 0)
const TITLE = 'One look across the app: each section one surface, PRs as rows, slim switches.'
const HEAD = 'One look across the app'
const ITEM = '1. **' + TITLE + '** *(L · polish)* The maintainer (2026-10-08): "I\'d go with A".\n'
  + '   Built in five parts, in the spec\'s order. Part 1 built 2026-10-08: the fonts, the look\'s shades, flat surfaces,\n'
  + '   slim switches, sentence-case headings and the tab bar (`tests/looks/one-look-1-*.png`). Next, part 2: the main\n'
  + '   page\'s rows, Reviewing now, the header row and the side column (headings inside their surfaces, the − 1 +\n'
  + '   stepper). Then part 3: My PRs with its opened row; part 4: Settings and dialogs; part 5: the other panels.\n'
const OTHER = '2. **Another item.** *(S · bug)* Text.\n'
// A WORK.md: its "Next:" line, then its Queue
const work = (next: string, items = ITEM + OTHER) =>
  '# Work\n\n## In progress\n\nNext: ' + next + '\n\n## Queue (in order)\n\n' + items + '\n## Done\n'
const PART_2 = "One look across the app, part 2 of 5: the main page's rows, Reviewing now, the header row and the side column"

type Subjects = string | Record<string, string>
// git as the reader asks it: <shows> each "<ref>:WORK.md" (HEAD in the build folder), <subject> the commit's title (or
// each commit's, by its sha), <released> the subjects in the newest release
function git(shows: Record<string, string>, subject: Subjects = '', released = '') {
  return (argv: string[]) => {
    const ref = argv.find((a) => a.endsWith(':WORK.md'))
    if (ref) return shows[(argv[2] === WORK + '/dev' ? 'dev ' : '') + ref] ?? ''
    if (argv.some((a) => a.startsWith('--grep='))) return released
    if (argv.includes('--format=%s')) return typeof subject === 'string' ? subject : subject[argv[argv.length - 1]!] ?? ''
    if (argv.includes('--sort=-v:refname')) return 'v1.122.4\nv1.122.3\n'
    return ''
  }
}
const io = (shows: Record<string, string>, subject: Subjects = '', released = '') => fakeIo({ now: NOW, runs: git(shows, subject, released) })
const input = (more: Partial<FlightInput>): FlightInput =>
  ({ testing: null, building: null, ship: null, rerunning: null, releasing: null, waiting: null, runner: { running: true }, ...more })
const building = (item: string): Building => ({ item, minutes: 10, seconds: 600, note: '', label: 'build', cost: 1.5, expected: 30 })

test('while part 2 builds: the title before its colon, the part of how many, and what it does, from its text', async () => {
  const w = io({ 'dev HEAD:WORK.md': work('Another item.') })                        // "Next:" names another item
  expect((await flight(w, [], input({ building: building(TITLE) })))?.item).toBe(PART_2)
})

test("WORK.md's Next: line names the part, though the item's text still says an older one", async () => {
  const next = "One look across the app, part 4: Settings and dialogs, the opened My PRs row's words (its state sentence)."
  const w = io({ 'dev HEAD:WORK.md': work(next) })
  expect((await flight(w, [], input({ building: building(TITLE) })))?.item)
    .toBe("One look across the app, part 4 of 5: Settings and dialogs, the opened My PRs row's words")
})

const SHIPPED = [
  '2026-10-08 21:53 start: ' + TITLE + ' (while the item before is tested)',
  '2026-10-08 22:44   build session: READY abc1234def ' + TITLE + ' · 13.10 M units since 2026-10-08T18:53:54Z (654 replies)',
  '2026-10-08 22:44   abc1234 parses (the tests job tests its release)',
  '2026-10-08 22:46   pushed abc1234 to main',
]
const PART_1 = 'One look across the app, part 1: new fonts, smaller switches, plain tabs and flat cards'

test('part 1 at Release says its own number, as its commit does; part 2, building beside it, says its own', async () => {
  const w = io({ 'abc1234:WORK.md': work('One look across the app, part 2: the main page\'s rows.'),
    'dev HEAD:WORK.md': work('One look across the app, part 2: the main page\'s rows.') }, PART_1)
  const releasing = { version: 'v1.122.4', minutes: 2, seconds: 120 }
  const s = await shipping(w, SHIPPED, '', releasing)
  const f = await flight(w, SHIPPED, input({ ship: s, releasing, building: building(TITLE) }))
  expect(f?.item).toBe('One look across the app, part 1 of 5: new fonts, smaller switches, plain tabs and flat cards')
  expect(f?.stages.map((x) => [x.name, x.state])).toEqual([['Build', 'done'], ['Check', 'done'], ['Push', 'done'], ['Release', 'running']])
  expect(f?.next?.item).toBe("One look across the app, part 2 of 5: the main page's rows")
})

test('the last part takes the item out: its total from the WORK.md before its commit', async () => {
  const w = io({ 'abc1234:WORK.md': work('Another item.', OTHER), 'abc1234~1:WORK.md': work('Another item.') },
    'One look across the app, part 5: the other panels')
  const f = await flight(w, SHIPPED, input({ ship: await shipping(w, SHIPPED, '', null) }))
  expect(f?.item).toBe('One look across the app, part 5 of 5: the other panels')
})

test('the item built and waiting to ship says its part, from its commit; the next one held, from its build folder', async () => {
  const ready = '2026-10-08 23:30   build session: READY def5678abc ' + TITLE + ' · 9.00 M units since 2026-10-08T18:53:54Z (300 replies)'
  const log = [...SHIPPED.slice(0, 3), ready]
  const w = io({ 'abc1234:WORK.md': work('x'), 'def5678abc:WORK.md': work('x') },
    { abc1234: PART_1, def5678abc: 'One look across the app, part 2: PRs as rows, a bigger Reviewing now' })
  const built = await flight(w, log, input({ ship: await shipping(w, log, '', null), waiting: TITLE }))
  expect(built?.next).toEqual({ state: 'built', item: 'One look across the app, part 2 of 5: PRs as rows, a bigger Reviewing now' })
  const h = io({ 'abc1234:WORK.md': work('x'), 'dev HEAD:WORK.md': work('One look across the app, part 3: My PRs with its opened row.') },
    PART_1)
  const held = await flight(h, SHIPPED, input({ ship: await shipping(h, SHIPPED, '', null), runner: { running: false },
    queue: { next: [{ title: TITLE.slice(0, -1) }] } }))
  expect(held?.next).toEqual({ state: 'held', item: 'One look across the app, part 3 of 5: My PRs with its opened row' })
})

const MOVE_A = 'Move-out: health into a plugin.'
const MOVE_B = 'Move-out: reviews into a plugin.'
const MOVES = '1. **' + MOVE_A + '** *(L · feature)* Text.\n2. **' + MOVE_B + '** *(L · feature)* Built in three parts. Part 1 built\n'
  + '   2026-10-09: its api.\n'

test('items that share the words before their colon: only the one in parts says so, with its own parts shipped', async () => {
  const released = ['Move-out, part 1: reviews api', 'Move-out, part 3: health docs', 'Move-out, part 2: health hooks',
    'Move-out, part 1: health api'].join('\n')                                   // newest first: health's three, then reviews' first
  const text = work('Move-out, part 2: reviews hooks.', MOVES)
  const w = io({ 'dev HEAD:WORK.md': text }, '', released)
  w.files['/check/WORK.md'] = text
  expect((await queue(w, filesOf(w, { work: '/check/WORK.md' }), null, null)).next.map((i) => i.parts))
    .toEqual([undefined, { total: 3, shipped: 1 }])
  expect((await flight(w, [], input({ building: building(MOVE_B) })))?.item).toBe('Move-out, part 2 of 3: reviews hooks')
  expect((await flight(w, [], input({ building: building(MOVE_A) })))?.item).toBe('Move-out: health into a plugin')
  const before = io({}, '', released.split('\n').slice(1).join('\n'))        // only health's parts released yet
  before.files['/check/WORK.md'] = text
  expect((await queue(before, filesOf(before, { work: '/check/WORK.md' }), null, null)).next[1]?.parts).toEqual({ total: 3, shipped: 0 })
})

test('an item with no parts keeps its title, building or shipped; its base decides, not main', async () => {
  const plainWork = work('Another item.')
  expect((await flight(io({ 'dev HEAD:WORK.md': plainWork }), [], input({ building: building('Another item.') })))?.item)
    .toBe('Another item')
  const w = io({ 'abc1234:WORK.md': plainWork }, 'Another item. With its story.')
  expect((await flight(w, SHIPPED, input({ ship: await shipping(w, SHIPPED, '', null) })))?.item).toBe(TITLE.slice(0, -1))
  const base = work('Another item.', '1. **' + TITLE + '** *(L · polish)* Text.\n')     // part 1 builds: not split yet
  const first = io({ 'dev HEAD:WORK.md': base, 'origin/main:WORK.md': work('Another item.') })
  expect((await flight(first, [], input({ building: building(TITLE) })))?.item).toBe(TITLE.slice(0, -1))
})

test('the Queue: "5 parts · 1 shipped" from its text and the released commits that name a part', async () => {
  const released = [PART_1, PART_1, 'Other item, part 3: x', 'One look across the app, at last'].join('\n')   // part 1, twice
  const w = io({}, '', released)
  w.files['/check/WORK.md'] = work('Another item.')
  const q = await queue(w, filesOf(w, { work: '/check/WORK.md' }), TITLE, null)
  expect(q.next.map((i) => [i.title, i.building, i.parts])).toEqual([[TITLE.slice(0, -1), true, { total: 5, shipped: 1 }],
    ['Another item', false, undefined]])
  const none = io({})
  none.files['/check/WORK.md'] = work('Another item.')
  expect((await queue(none, filesOf(none, { work: '/check/WORK.md' }), null, null)).next[0]?.parts).toEqual({ total: 5, shipped: 0 })
})

test('how many parts, in words or digits; the title before its colon', () => {
  expect(partsIn(work('x', ITEM.replace('five', '3')), TITLE)?.total).toBe(3)
  expect(partsIn(work('x', ITEM.replace('five', 'twelve')), TITLE)?.total).toBe(12)
  expect(partsIn(work('x', OTHER), TITLE)).toBeUndefined()                      // not in this text
  expect(partsIn(work('x'), 'Another item')).toBeNull()                          // there, not in parts
  expect([headOf(TITLE), headOf('No colon here.')]).toEqual([HEAD, 'No colon here'])
})

test('the item that ships is never also "built, next to ship": a waiting READY of the same commit is no next', async () => {
  const log = SHIPPED.slice(0, 3)                                                   // built, still shipping
  const w = io({ 'abc1234:WORK.md': work('x') }, PART_1)
  const f = await flight(w, log, input({ ship: await shipping(w, log, '', null), waiting: TITLE }))
  expect(f?.next).toBeNull()
})

test("the Queue lists main's WORK.md, not the build folder's older copy; the building item still finds its tag there",
  async () => {
    const stale = work('Another item.', ITEM + OTHER + '3. **Built in the cloud.** *(S · bug)* Text.\n')
    const main = work('Another item.', OTHER.replace('2.', '1.'))
    const w = io({ 'dev HEAD:WORK.md': stale, 'origin/main:WORK.md': main })
    expect((await queue(w, filesOf(w), null, null)).next.map((i) => i.title)).toEqual(['Another item'])
    const b = await queue(w, filesOf(w), TITLE, null)                    // taken out of main by its own build
    expect(b.next.map((i) => [i.title, i.size, i.building])).toEqual([[TITLE.slice(0, -1), 'L', true], ['Another item', 'S', false]])
  })
