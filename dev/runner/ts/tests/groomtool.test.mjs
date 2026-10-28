// The tool groom (runner/ts/tools/groom.mjs, its pure part runner/ts/groomsort.ts) in temp folders: a list put in the
// order by the fewest moves, each said; the place a new item gets; an item written as a bullet numbered; the Queued:
// lines from git, once; the turns, saved and moved on past an item started (not a pinned, placed-last or 3-day one;
// the tools' and a folder's own); a 3-day item said once; the groom session's drops (through the runners' inboxes, a
// tools item's file deleted), asks, begin and summary. The order itself: devboard/tests/order.test.ts. Run:
//   node --test runner/ts/tests/groomtool.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { groomed, place, summary } from '../groomsort.ts'
import { read, readable } from '../queuefile.ts'
import { tempDir } from './tempdir.mjs'
import * as G from '../tools/groom.mjs'

const item = (n, title, tag, more = '') => [`${n}. **${title}.** *(${tag})* Text.` + (more ? ` ${more}` : ''), '   More.']
const titles = (blocks) => blocks.map((b) => readable(b).replace(/\.+$/, ''))
const ago = (hours, now = new Date()) => `   Queued: ${ymdhm(new Date(now.getTime() - hours * 3600_000))}`
const NOW = new Date(2026, 9, 21, 12, 0)

const WORK = `# Work

## Waiting for the maintainer

- **A question.** Should it?
  More words.
- **Another question.** Or not?

## Bugs (in order)

1. **A big bug.** *(M · bug)* Text.
2. **A small bug.** *(S · bug)* Text.

## Queue (in order)

1. **A polish.** *(S · polish)* Text.
2. **A feature.** *(M · feature)* Text.
3. **A small behaviour.** *(S · behaviour)* Text.

## Later
`

// The tool's files in a temp folder of <it>'s: its turns (none: a fresh start), its record, the inboxes, a fake queue
// folder; what it prints and warns, captured
function home(it, turns = { queue: 0, bugs: 0, testfix: 0, tools: 0, said: [] }) {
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
    inbox: { queue: join(d, 'inbox'), waiting: join(d, 'inbox'), bugs: join(d, 'inbox', 'bugs'), testfix: join(d, 'inbox', 'tests') },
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

test('a file\'s lists sorted in place, each move said with the next turn, and a second sort changes nothing', (it) => {
  const h = home(it)
  const path = h.file('WORK.md', WORK)
  assert.deepEqual(G.sort(path, ['queue', 'bugs']), ['3 → 1 A small behaviour.', 'turn S', '2 → 1 A small bug.', 'turn S'])
  const text = readFileSync(path, 'utf8')
  assert.ok(text.includes('1. **A small behaviour.** *(S · behaviour)* Text.\n2. **A polish.**'))
  assert.ok(text.includes('1. **A small bug.** *(S · bug)* Text.\n2. **A big bug.**'))
  assert.ok(text.includes('- **A question.** Should it?\n  More words.\n'))
  assert.deepEqual(G.sort(path, ['queue', 'bugs']), [])
  assert.equal(readFileSync(path, 'utf8'), text)
})

test('an item written as a bullet is numbered, said and sorted; one whose title never closes moves with no crash', (it) => {
  const h = home(it)
  const path = h.file('work.md', '## Waiting for the maintainer\n\n- **A question.** Should it?\n  More words.\n\n## Queue (in order)\n\n' +
    '1. **A feature.** *(M · feature)* Text.\n- **A bullet that runs\n  on.** *(S · behaviour)* Text.\n  More.\n' +
    '* **A star.** *(L · behaviour)* Text.\n- **No end. Text.\n\n## Done\n')
  assert.deepEqual(G.sort(path, ['queue']), ['numbered (it was a bullet): A bullet that runs on.',
    'numbered (it was a bullet): A star.', '1 → 2 A feature.', 'turn S'])
  const text = readFileSync(path, 'utf8')
  assert.ok(text.includes('## Queue (in order)\n\n1. **A bullet that runs\n   on.** *(S · behaviour)* Text.\n   More.\n' +
    '2. **A feature.** *(M · feature)* Text.\n3. **A star.** *(L · behaviour)* Text.\n- **No end. Text.\n'))
  assert.deepEqual(G.sort(path, ['queue']), [])
  const broken = h.file('t2/work.md', '## Queue (in order)\n\n1. **B.** *(M · bug)* x\n2. **C.** *(M · bug)* x\n3. **No end *(S · bug)* x\n- **D.** *(S · bug)* x\n')
  assert.ok(G.sort(broken, ['queue']).includes('numbered (it was a bullet): D.'))
  assert.ok(readFileSync(broken, 'utf8').includes('1. **No end *(S · bug)* x\n2. **D.**'))
})

test('items with no Queued line get it from git once; one not committed gets none', (it) => {
  const h = home(it)
  const repo = join(h.d, 'repo')
  mkdirSync(repo)
  const commit = (text, when) => {
    writeFileSync(join(repo, 'WORK.md'), text)
    const env = { ...process.env, GIT_COMMITTER_DATE: when, GIT_AUTHOR_DATE: when, GIT_CONFIG_GLOBAL: '/dev/null' }
    for (const args of [['add', 'WORK.md'], ['-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-qm', 'x']]) {
      spawnSync('git', ['-C', repo, ...args], { env })
    }
  }
  spawnSync('git', ['init', '-q', repo])
  const head = '## Queue (in order)\n\n'
  const old = '1. **An old one.** *(M · feature)* Text.\n   More.\n'
  const wraps = '2. **A title that runs\n   on.** *(M · feature)* Text.\n'
  const kept = '3. **Stamped already.** *(M · feature)* Text.\n   Queued: 2026-10-20 10:00\n'
  commit(head + old + '\n## Done\n', '2026-10-01T09:30:00+00:00')
  commit(head + old.replace('More.', 'More words.') + wraps + kept + '\n## Done\n', '2026-10-05T12:00:00+00:00')
  const path = join(repo, 'WORK.md')
  writeFileSync(path, readFileSync(path, 'utf8').replace('\n## Done', '4. **Not committed.** *(M · feature)* Text.\n\n## Done'))
  const said = G.sort(path, ['queue'])
  assert.deepEqual(said.slice(0, 2), ['stamped from git: An old one.', 'stamped from git: A title that runs on.'])
  const text = readFileSync(path, 'utf8')
  assert.ok(text.includes(`1. **An old one.** *(M · feature)* Text.\n   More words.\n   Queued: ${ymdhm(new Date('2026-10-01T09:30:00Z'))}\n`))
  assert.ok(text.includes(`   on.** *(M · feature)* Text.\n   Queued: ${ymdhm(new Date('2026-10-05T12:00:00Z'))}\n`))
  assert.ok(!text.includes('**Not committed.** *(M · feature)* Text.\n   Queued'))
  assert.equal(text.split('Queued:').length - 1, 3)
  assert.ok(!G.sort(path, ['queue']).some((s) => s.startsWith('stamped')))   // once
})

const TURNS_WORK = (stamp) => '## Queue (in order)\n\n1. **S one.** *(S · feature)* x\n2. **S two.** *(S · feature)* x\n' +
  '3. **M one.** *(M · feature)* x\n4. **M two.** *(M · feature)* x\n' +
  `5. **Old L.** *(L · feature)* x\n${stamp}\n6. **Pin.** *(M · feature)* x Pinned: first.\n` +
  '7. **Last.** *(S · bug)* x\n   Placed: last\n\n## Done\n'

test('the turn: the sort starts from it, a started item moves it on, not a pinned, placed-last, 3-day or missing one', (it) => {
  const h = home(it, { queue: 3, said: [] })
  const path = h.file('WORK.md', TURNS_WORK(ago(73, NOW)))
  const said = G.sort(path, ['queue'])
  assert.ok(said.includes('turn M') && said.includes('waited 3 days: Old L. goes next'))
  assert.deepEqual(titles(read(readFileSync(path, 'utf8'), 'queue').items), ['Pin', 'Old L', 'M one', 'M two', 'S one', 'S two', 'Last'])
  for (const t of ['Pin', 'Old L', 'Last', 'Not there']) G.turn(path, 'queue', t)
  assert.equal(h.turns().queue, 3)
  G.turn(path, 'queue', 'M one.')                   // the first of the turns: M, then one on
  assert.equal(h.turns().queue, 4)
  G.turn(path, 'queue', 'S one')                    // M one, then S one: two on, round the six
  assert.equal(h.turns().queue, 0)
})

test('a 3-day item is said once until it leaves; each list says its own once', (it) => {
  const h = home(it)
  const path = h.file('WORK.md', TURNS_WORK(ago(73, NOW)))
  assert.ok(G.sort(path, ['queue']).includes('waited 3 days: Old L. goes next'))
  assert.ok(!G.sort(path, ['queue']).some((s) => s.startsWith('waited')))
  assert.deepEqual(h.turns().said, ['WORK.md/queue: Old L.'])
  writeFileSync(path, readFileSync(path, 'utf8').replace('Queued:', 'Was:'))
  G.sort(path, ['queue'])
  assert.deepEqual(h.turns().said, [])
  const old = ago(80, NOW)
  writeFileSync(path, `## Bugs (in order)\n\n1. **Old B.** *(M · bug)* x\n${old}\n\n## Queue (in order)\n\n1. **Old Q.** *(M · feature)* x\n${old}\n\n## Done\n`)
  const count = (lane) => G.sort(path, [lane]).filter((s) => s.startsWith('waited 3 days')).length
  assert.deepEqual(['queue', 'bugs', 'queue', 'bugs'].map(count), [1, 1, 0, 0])
  assert.deepEqual(h.turns().said.sort(), ['WORK.md/bugs: Old B.', 'WORK.md/queue: Old Q.'])
})

test('an untagged or bad-dated item breaks no sort; a missing turn file starts at the first S, said once', (it) => {
  const h = home(it, null)
  const path = h.file('WORK.md', '## Queue (in order)\n\n1. **No tag.** x\n   Queued: 2026-01-01 00:00\n' +
    '2. **Bad date.** *(S · feature)* x\n   Queued: 2026-13-40 05:03\n3. **Fine.** *(S · feature)* x\n\n## Done\n')
  const first = captured(() => G.sort(path, ['queue']))
  assert.deepEqual(first.value, [])
  assert.deepEqual(first.err, ['queue turns: no state/queue-turns.json, starting at the first S'])
  assert.equal(h.turns().queue, 0)
  assert.deepEqual(captured(() => G.sort(path, ['queue'])).err, [])
  writeFileSync(path, '## Queue (in order)\n\n1. **L one.** *(L · feature)* x\n2. **M one.** *(M · feature)* x\n3. **L two.** *(L · feature)* x\n\n## Done\n')
  assert.deepEqual(G.sort(path, ['queue']), ['1 → 2 L one.', 'turn M'])   // slot 0 is S: none, so M
})

test("the tools' work.md and a queue folder have their own turn; a folder's files are the list", (it) => {
  const h = home(it, { queue: 3, tools: 0, said: [] })
  G.turn(h.file('t/work.md', TURNS_WORK('')), 'queue', 'S one')
  assert.deepEqual([h.turns().queue, h.turns().tools], [3, 1])
  h.file('q/tools/a.item', '**S one** *(S · bug)* x\n')
  h.file('q/tools/b.item', '**M one** *(M · bug)* x\n')
  G.turn(join(h.d, 'q', 'tools'), 'queue', 'M one')   // S one is still in the folder: its slot, then M one's own
  assert.equal(h.turns().tools, 3)
})

test("the groom's drops: through the runners' inboxes, a tools item's file cut; asks kept; begin keeps the other scope", (it) => {
  const h = home(it)
  h.file('queue/tools/shipped-one.item', '**Shipped one.** *(S · polish)* x\n')
  h.file('queue/tools/kept-one.item', '**Kept one.** *(M · feature)* x\n')
  h.file('queue/tools/later-one.item', '**Later one.** *(M · feature)* x\n')
  G.at.repo = join(h.d, 'none')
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

test("PR Watch's items leave through the inboxes; two titles alike for 40 letters leave two files, the same title one", (it) => {
  const h = home(it)
  const a = 'merged.test_merged.Merged.test_a_branch_another fails'
  const b = 'merged.test_merged.Merged.test_a_branch_deleted fails'
  const text = WORK.replace('A big bug', a).replace('A small bug', b)
  const drop = (lane, start, why) => {
    const title = G.find(lane, start, text)
    G.removal(G.at.inbox[lane], title, why)
    return title
  }
  assert.equal(G.find('bugs', 'Not there', text), null)
  drop('waiting', 'Another', 'answered')
  assert.equal(readFileSync(join(G.at.inbox.waiting, 'remove-groom-another-question.txt'), 'utf8'),
    'Another question\nWhy: answered\n')            // the why goes into its Parked line
  drop('bugs', a, 'fixed')
  drop('bugs', b, 'fixed')
  drop('bugs', a, 'fixed again')                    // the same title again: no third file
  const files = readdirSync(G.at.inbox.bugs).sort()
  assert.deepEqual(files, ['remove-groom-merged-test-merged-merged-test-a-branch-2.txt',
    'remove-groom-merged-test-merged-merged-test-a-branch.txt'])
  assert.deepEqual(files.map((f) => readFileSync(join(G.at.inbox.bugs, f), 'utf8')), [b + '\nWhy: fixed\n', a + '\nWhy: fixed\n'])
  rmSync(join(G.at.inbox.bugs, files[1]))           // a applied, b still waits at -2
  drop('bugs', b, 'fixed again')                    // b again: kept at -2, not a new file
  assert.deepEqual(readdirSync(G.at.inbox.bugs), [files[0]])
})

test('a wrong call says how and exits 2', async () => {
  const wrong = captured(() => G.main(['begin']))
  assert.equal(await wrong.value, 2)
  assert.match(wrong.err[0], /^usage: run-queue\.sh groom sort /)
})
