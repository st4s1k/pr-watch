// The tool groom (runner/ts/tools/groom.mjs, its pure part runner/ts/groomsort.ts) in temp folders: a list put in the
// order by the fewest moves; the place a new item gets; the turns, saved and moved on past an item started (not a
// pinned, placed-last or 3-day one; the tools' and a folder's own); the groom session's drops (a tools item's file
// cut), asks, begin and summary. The order itself: devboard/tests/order.test.ts. Run:
//   node --no-warnings --test runner/ts/tests/groomtool.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { groomed, place, summary } from '../groomsort.ts'
import { readable } from '../queuefile.ts'
import { tempDir } from './tempdir.mjs'
import * as G from '../tools/groom.mjs'

const item = (n, title, tag, more = '') => [`${n}. **${title}.** *(${tag})* Text.` + (more ? ` ${more}` : ''), '   More.']
const titles = (blocks) => blocks.map((b) => readable(b).replace(/\.+$/, ''))
const ago = (hours, now = new Date()) => `   Queued: ${ymdhm(new Date(now.getTime() - hours * 3600_000))}`
const NOW = new Date(2026, 9, 21, 12, 0)

// The tool's files in a temp folder of <it>'s: its turns (none: a fresh start), its record, a fake queue folder; what it prints and warns, captured
function home(it, turns = { queue: 0, bugs: 0, testfix: 0, tools: 0 }) {
  const d = tempDir(it, 'groom')
  mkdirSync(join(d, 'state'))
  if (turns) writeFileSync(join(d, 'state', 'queue-turns.json'), JSON.stringify(turns))
  const saved = { ...G.at }
  it.after(() => Object.assign(G.at, saved))
  const commits = []
  const cuts = []
  const errors = []
  const tools = join(d, 'queue', 'tools')
  Object.assign(G.at, {
    turns: join(d, 'state', 'queue-turns.json'), record: join(d, 'state', 'groom.json'),
    now: () => NOW,
    queue: {                                        // the tools' queue folder, no git: the commit's message is the check
      find: (lane, start) => readdirSync(tools).map((n) => n.slice(0, -5))
        .find((n) => readFileSync(join(tools, n + '.item'), 'utf8').startsWith('**' + start)) ?? null,
      titleIn: (lane, name) => /^\*\*(.*?)\*\*/.exec(readFileSync(join(tools, name + '.item'), 'utf8'))[1],
      drop: (lane, name, why) => {                  // to later/ when valuable, else deleted (queuedir.mjs)
        if (why.includes('unsaved')) return { refused: `tools/${name}.json: not in git yet, kept` }
        cuts.push([name, why])
        rmSync(join(tools, name + '.item'))
        return { to: why.includes('valuable') ? 'later' : 'deleted' }
      },
      save: (message) => commits.push(message),
      notQueued: (line) => errors.push(line),
      locked: (fn) => fn(),
    },
  })
  const file = (name, text) => {
    const path = join(d, name)
    mkdirSync(join(path, '..'), { recursive: true })
    writeFileSync(path, text)
    return path
  }
  const saved2 = () => JSON.parse(readFileSync(G.at.turns, 'utf8'))
  return { d, tools, commits, cuts, errors, file, turns: saved2, record: () => JSON.parse(readFileSync(G.at.record, 'utf8')) }
}

// <fn>() with what it prints and warns kept: { value, out, err }
function captured(fn) {
  const out = []
  const err = []
  const log = console.log
  const error = console.error
  const write = process.stderr.write
  console.log = (line) => out.push(String(line))
  console.error = (line) => err.push(String(line))
  process.stderr.write = (text) => err.push(String(text).replace(/\n$/, '')) || true
  try {
    return { value: fn(), out, err }
  } finally {
    Object.assign(console, { log, error })
    process.stderr.write = write
  }
}

test('the fewest moves: equal ones keep the order they came in, a sorted list moves nothing', () => {
  const blocks = [['1. **Move-out: a part.** *(S · bug)* Text.'], item(2, 'L feature', 'L · feature'), item(3, 'S polish', 'S · polish'),
    item(4, 'S bug', 'S · bug'), item(5, 'S polish two', 'S · polish'), item(6, 'M bug', 'M · bug')]
  assert.deepEqual(titles(groomed(blocks, 0, NOW)[0]), ['S bug', 'S polish', 'S polish two', 'M bug', 'L feature', 'Move-out: a part'])
  const few = [item(1, 'A', 'M · feature'), item(2, 'B', 'M · feature'), item(3, 'C', 'M · feature'), item(4, 'D', 'S · behaviour')]
  const [ordered, moves] = groomed(few, 0, NOW)
  assert.deepEqual(moves, [['D.', 4, 1]])
  assert.deepEqual(groomed(ordered, 0, NOW)[1], [])
})

test('a new item goes after the pinned ones and after its own size and kind; one pinned after an item, right after it', () => {
  const items = ['**Pinned L.** *(L · behaviour)* Pinned: first.', '**Pinned S.** *(S · polish)* Pinned: first.',
    '**M feature.** *(M · feature)* x', '**S polish.** *(S · polish)* x', '**S behaviour.** *(S · behaviour)* x']
  const [spot, ordered] = place(items, '**New.** *(M · behaviour)* x', 0, NOW)
  assert.equal(spot, 5)                             // not before the S items (2026-10-07's wrong place)
  assert.deepEqual(ordered.slice(3).map((o) => o.split('**')[1]), ['S polish.', 'M feature.'])
  assert.equal(place(items, '**Another.** *(S · polish)* x', 0, NOW)[0], 5)
  const three = ['**M feature.** *(M · feature)* x', '**S polish.** *(S · polish)* x', '**L feature.** *(L · feature)* x']
  assert.equal(place(three, '**New.** *(XL · polish)* x\nPinned: right after "M feature."', 0, NOW)[0], 3)   // not at the end
  const older = ['**Old one.** *(S · bug)* x', `**Old two.** *(S · bug)* x\nQueued: ${ymdhm(new Date(NOW - 3600_000))}`]
  assert.equal(place(older, '**New.** *(S · bug)* x', 0, NOW)[0], 3)   // after the older ones, stamped or not
})

test("queue-add's place is where the sort puts it, from each of the six turns", () => {
  const items = ['**S one.** *(S · feature)* x', '**S two.** *(S · feature)* x', '**M one.** *(M · feature)* x',
    '**L one.** *(L · feature)* x']
  const fresh = '**New M.** *(M · bug)* x'
  for (let turn = 0; turn < 6; turn++) {
    const [spot, rest] = place(items, fresh, turn, NOW)
    const names = titles(groomed([...items, fresh].map((i) => ['0. ' + i]), turn, NOW)[0])
    assert.equal(names[spot - 1], 'New M', `turn ${turn}`)
    assert.deepEqual(names.filter((n) => n !== 'New M'), rest.map((r) => r.split('**')[1].replace(/\.$/, '')))
  }
})

// A queue folder of item files in <it>'s temp folder, its Old L stamped <stamp>
function listed(h, stamp) {
  const files = { 's-one': '**S one.** *(S · feature)* x\n', 's-two': '**S two.** *(S · feature)* x\n',
    'm-one': '**M one.** *(M · feature)* x\n', 'm-two': '**M two.** *(M · feature)* x\n',
    'old-l': `**Old L.** *(L · feature)* x\n${stamp}\n`, pin: '**Pin.** *(M · feature)* x\nPinned: first\n',
    last: '**Last.** *(S · bug)* x\nPlaced: last\n' }
  for (const [name, text] of Object.entries(files)) h.file(`q/app/${name}.item`, text)
  return join(h.d, 'q', 'app')
}

test('the turn: a started item moves it on, not a pinned, placed-last, 3-day or missing one', (it) => {
  const h = home(it, { queue: 3 })
  const folder = listed(h, ago(73, NOW))
  for (const t of ['Pin', 'Old L', 'Last', 'Not there']) G.turn(folder, 'queue', t)
  assert.equal(h.turns().queue, 3)
  G.turn(folder, 'queue', 'M one.')                 // the first of the turns: M, then one on
  assert.equal(h.turns().queue, 4)
  G.turn(folder, 'queue', 'S one')                  // M one, then S one: two on, round the six
  assert.equal(h.turns().queue, 0)
})

test('an untagged or bad-dated item breaks no turn; a missing turn file starts at the first S, said once', (it) => {
  const h = home(it, null)
  h.file('q/app/no-tag.item', '**No tag.** x\nQueued: 2026-01-01 00:00\n')
  h.file('q/app/bad-date.item', '**Bad date.** *(S · feature)* x\nQueued: 2026-13-40 05:03\n')
  h.file('q/app/fine.item', '**Fine.** *(S · feature)* x\n')
  const folder = join(h.d, 'q', 'app')
  const first = captured(() => G.turn(folder, 'queue', 'Fine'))
  assert.deepEqual(first.err, ['queue turns: no state/queue-turns.json, starting at the first S'])
  assert.equal(h.turns().queue, 2)                  // the item before it took a slot too
  assert.deepEqual(captured(() => G.turn(folder, 'queue', 'Bad date')).err, [])
})

test('the tools\' and the tests\' queue folders have their own turn; a folder\'s files are the list', (it) => {
  const h = home(it, { queue: 3, tools: 0, testfix: 0 })
  h.file('q/tools/a.item', '**S one** *(S · bug)* x\n')
  h.file('q/tools/b.item', '**M one** *(M · bug)* x\n')
  G.turn(join(h.d, 'q', 'tools'), 'queue', 'M one')   // S one is still in the folder: its slot, then M one's own
  assert.equal(h.turns().tools, 2)                  // S one, then M one
  h.file('q/tests/a.item', '**S one** *(S · bug)* x\n')
  G.turn(join(h.d, 'q', 'tests'), 'bugs', 'S one')
  assert.deepEqual([h.turns().queue, h.turns().testfix], [3, 1])
})

test("the groom's drops: a tools item's file cut; asks kept; begin keeps the other scope", (it) => {
  const h = home(it)
  h.file('queue/tools/shipped-one.item', '**Shipped one.** *(S · polish)* x\n')
  h.file('queue/tools/kept-one.item', '**Kept one.** *(M · feature)* x\n')
  h.file('queue/tools/later-one.item', '**Later one.** *(M · feature)* x\n')
  G.begin('queues')
  const dropped = captured(() => G.drop('tools', 'Shipped', 'in abc1234'))
  assert.deepEqual([dropped.value, dropped.out], [true, ['dropped from tools: Shipped one.']])
  assert.equal(process.env.QUEUE_BY, 'the groom')   // the queue.log line says who
  assert.deepEqual(readdirSync(h.tools), ['kept-one.item', 'later-one.item'])
  assert.deepEqual(h.commits, ['dropped: Shipped one.'])
  assert.deepEqual(h.cuts, [['shipped-one', 'in abc1234']])
  assert.deepEqual(h.record().dropped, [{ list: 'tools', title: 'Shipped one', why: 'in abc1234', to: 'deleted' }])
  assert.equal(captured(() => G.drop('tools', 'Shipped', 'again')).value, false)   // gone: nothing to drop
  const kept = captured(() => G.drop('tools', 'Kept', 'unsaved'))   // refused (not in git yet): said, kept, not recorded
  assert.deepEqual([kept.value, kept.err, h.errors], [false, ['groom drop: tools/kept-one.json: not in git yet, kept'],
    ['queue move: tools/kept-one.json: not in git yet, kept']])
  assert.equal(h.record().dropped.length, 1)
  G.main(['ask', 'tools', 'Kept', 'maybe in abc1234'])
  G.begin('queues')                                 // the tools' entries stay
  assert.deepEqual(h.record().asks, [{ list: 'tools', title: 'Kept one', why: 'maybe in abc1234' }])
  captured(() => G.drop('tools', 'Later', 'cut, valuable: a good idea'))   // valuable: to later
  assert.equal(G.summaryOf('tools'), '1 to later: Later one (tools: cut, valuable: a good idea) · 1 deleted: Shipped one ' +
    '(tools: in abc1234) · 1 asked: Kept one (tools: maybe in abc1234)')
  assert.equal(G.summaryOf('queues'), '0 to later · 0 deleted · 0 asked')
  assert.equal(summary({ dropped: [{ list: 'bugs', title: 'B', why: 'dup' }] }, 'queues'),   // through an inbox: the runner parks it
    '0 to later · 0 deleted · 1 cut: B (bugs: dup) · 0 asked')
  G.begin('tools')
  assert.deepEqual([h.record().dropped, h.record().asks], [[], []])
})

test('a wrong call says how and exits 2', async () => {
  const wrong = captured(() => G.main(['begin']))
  assert.equal(await wrong.value, 2)
  assert.match(wrong.err[0], /^usage: run-queue\.sh groom turn /)
})
