// The tool groom (runner/ts/tools/groom.mjs, its pure part runner/ts/groomsort.ts) in temp folders: the place a new item
// gets; the turns, saved and moved on past an item started (not a
// pinned, placed-last or 3-day one; the tools' and a folder's own); the groom session's drops (an item's file cut
// in the queue, bugs and tools lanes), asks, begin and summary. The order itself: devboard/tests/order.test.ts. Run:
//   node --no-warnings --test runner/ts/tests/groomtool.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { place, summary } from '../groomsort.ts'
import { tempDir } from './tempdir.mjs'
import * as G from '../tools/groom.mjs'

const item = (n, title, tag, more = '') => [`${n}. **${title}.** *(${tag})* Text.` + (more ? ` ${more}` : ''), '   More.']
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
  const folder = (lane) => join(d, 'queue', lane)
  const tools = folder('tools')
  Object.assign(G.at, {
    turns: join(d, 'state', 'queue-turns.json'), record: join(d, 'state', 'groom.json'),
    now: () => NOW,
    queue: {                                        // the tools' queue folder, no git: the commit's message is the check
      find: (lane, start) => readdirSync(folder(lane)).map((n) => n.slice(0, -5))
        .find((n) => readFileSync(join(folder(lane), n + '.item'), 'utf8').startsWith('**' + start)) ?? null,
      titleIn: (lane, name) => /^\*\*(.*?)\*\*/.exec(readFileSync(join(folder(lane), name + '.item'), 'utf8'))[1],
      drop: (lane, name, why) => {                  // to later/ when valuable, else deleted (queuedir.mjs)
        if (why.includes('unsaved')) return { refused: `tools/${name}.json: not in git yet, kept` }
        cuts.push([name, why])
        rmSync(join(folder(lane), name + '.item'))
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

test("the groom's drops in the queue and bugs lanes: the item's file cut, committed and recorded", (it) => {
  const h = home(it)
  h.file('queue/app/old-feature.item', '**Old feature.** *(M · feature)* x\n')
  h.file('queue/bugs/old-bug.item', '**Old bug.** *(S · bug)* x\n')
  for (const [list, folder, name, title] of [['queue', 'app', 'old-feature', 'Old feature.'], ['bugs', 'bugs', 'old-bug', 'Old bug.']]) {
    assert.equal(captured(() => G.drop(list, title.slice(0, 7), 'in abc1234')).value, true)
    assert.deepEqual(readdirSync(join(h.d, 'queue', folder)), [])
    assert.equal(h.commits.at(-1), `dropped: ${title}`)
    assert.deepEqual(h.cuts.at(-1), [name, 'in abc1234'])
    assert.deepEqual(h.record().dropped.at(-1), { list, title: title.slice(0, -1), why: 'in abc1234', to: 'deleted' })
  }
})

test('a wrong call says how and exits 2', async () => {
  const wrong = captured(() => G.main(['begin']))
  assert.equal(await wrong.value, 2)
  assert.match(wrong.err[0], /^usage: run-queue\.sh groom turn /)
})

test('the turn is written under the lane id once state/.lane-ids is there, the old name gone; read by either', (it) => {
  const h = home(it, { queue: 3 })
  const folder = listed(h, ago(73, NOW))
  G.turn(folder, 'queue', 'M one.')
  assert.equal(h.turns().queue, 4)                  // no mark: the old name
  writeFileSync(join(h.d, 'state', '.lane-ids'), 'x\n')
  G.turn(folder, 'queue', 'S one')
  assert.deepEqual([h.turns().app, h.turns().queue], [0, undefined])
})

test("a groom session's begin keeps the asks the Rust code check wrote (by: check) and clears its own", (it) => {
  const h = home(it)
  writeFileSync(G.at.record, JSON.stringify({ at: 'x', dropped: [], asks: [
    { list: 'rust', title: 'From the check', why: 'w', by: 'check' }, { list: 'rust', title: 'From a session', why: 'w' }] }))
  G.begin('queues')
  assert.deepEqual(h.record().asks.map((a) => a.title), ['From the check'])
})
