// The error records (runner/ts/errorwatch.ts, errorstore.ts, cameback.ts) on the tool's real world (tools/errorwatch.mjs)
// in a temp folder: what the errors loop takes for its triage and when, what it keeps of each (state/errors.json), how
// far a bug it queued got from made-up queue.log lines, one that came back after its fix shipped (from a made-up PR
// Watch actions.log), and a bug dropped and queued again under a new title (made-up inbox files). PR Watch's command
// and queue-add are made up: nothing real is read or written. The board's rows: devboard/tests/reader-errors.test.ts.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { holds, opened, opening, updatesOf, versionOf } from '../cameback.ts'
import { follow, status } from '../../../devboard/hooks/reader/errors.ts'
import { landed } from '../../../devboard/hooks/reader/landed.ts'
import { sizeKind } from '../../../devboard/hooks/reader/shipping.ts'
import { folderItems } from '../../../devboard/hooks/reader/queuefolder.ts'
import { requeues } from '../../../devboard/hooks/reader/requeued.ts'
import { errorwatch, take, untake, ack, records } from '../errorwatch.ts'
import { errorWatchWorld, requeuedIn } from '../tools/errorwatch.mjs'
import { tempDir } from './tempdir.mjs'

const NOW = new Date(2026, 9, 6, 21, 0)
const TITLE = 'Background reviews may run git log.'
// PR Watch's updates: v1.155.0 until 08:00 UTC, v1.156.0 until 16:00, then v1.156.3
const UPDATES = '2026-10-06T08:00:00Z pr-watch auto-updated v1.155.0 -> v1.156.0 (app): downloaded; PR Watch.app swapped\n' +
  '2026-10-06T12:30:00Z web PR 7: background review started\n' +
  '2026-10-06T16:00:00Z pr-watch updated v1.156.0 -> v1.156.3 (app): swapped\n'
const FIX = 'Background reviews may run git log'
const AGAIN = 'Background reviews still run git log.'
const ITEM = `**${AGAIN}** *(S · bug)* The record says a step was refused: git log.\n`
const QUEUED = "bugs place 3 of 9: after 'x', before 'y'"

const record = (id, failing = '2026-10-06T17:00:00Z', more = {}) => ({ id, severity: 'warning', source: 'background reviews',
  message: `record ${id}`, detail: 'd', failingSince: failing, firstSeen: failing, recoveredAt: null, acknowledged: false, ...more })

// A made-up world in a temp folder: PR Watch's records (k.records), its actions.log, queue.log's lines (k.log), the bug
// runner's inbox (k.inbox); what was asked of PR Watch (k.calls), what queue-add was given (k.queued)
function kit(it) {
  const dir = tempDir(it, 'errorwatch')
  const home = join(dir, 'home')
  const prw = join(dir, 'pr-watch-state')
  mkdirSync(join(home, 'Library', 'Application Support', 'PR Watch'), { recursive: true })
  mkdirSync(prw)
  writeFileSync(join(home, 'Library', 'Application Support', 'PR Watch', 'config.json'), JSON.stringify({ state_dir: prw }))
  const k = { dir, actions: join(prw, 'actions.log'), inbox: join(dir, 'inbox-bugs'), records: [], log: [], calls: [], queued: [],
    added: { code: 0, said: QUEUED }, requeued: [], runner: [] }
  writeFileSync(k.actions, UPDATES)
  k.world = (minutes = 0, out = []) => errorWatchWorld({ state: join(dir, 'state'), log: join(dir, 'queue.log'), home }, {
    now: new Date(NOW.getTime() + minutes * 60000),
    ctl: (args) => {
      k.calls.push(args)
      if (args[0] === 'errors' && args[1] === '--json') return { code: 0, out: JSON.stringify(k.records) }
      if (args[0] === 'errors-ack') return { code: 0, out: String(args.length - 1) }
      return { code: 2, out: '' }
    },
    queueAdd: (name, item) => (k.queued.push([name, readFileSync(item, 'utf8')]), k.added),
    log: () => k.log,
    requeued: k.requeued,
    runnerErrors: () => k.runner,                   // the runners' own red errors (runnererrors.ts)
    print: (line) => out.push(line),
    fail: (line) => out.push('FAILED ' + line),
  })
  k.store = () => k.world().store()
  k.take = (minutes = 0) => take(k.world(minutes)).map((r) => r.id)
  k.cli = (...argv) => {                            // errorwatch <argv> at NOW: what it printed (a refusal: FAILED ...)
    const out = []
    errorwatch(k.world(0, out), argv)
    return out.join('\n')
  }
  k.list = () => JSON.parse(k.cli('--list'))
  k.taken = (...ids) => {                           // records <ids> taken by a batch at NOW (the first run noted nothing)
    k.records = []
    k.take(-30)
    k.records = ids.map((i) => record(i))
    assert.deepEqual(k.take(), ids)
  }
  return k
}

test('the first run notes what is there and tells only what comes after, once', (it) => {
  const k = kit(it)
  k.records = [record('a'), record('b')]
  assert.deepEqual(k.take(), [])
  k.records.push(record('c'))
  assert.deepEqual(k.take(), ['c'])
  assert.deepEqual(k.take(20), [])
})

test('new records within ten minutes of a batch wait for the next', (it) => {
  const k = kit(it)
  k.records = [record('a')]
  k.take()
  k.records = [record('a'), record('b')]
  assert.deepEqual(k.take(), ['b'])
  k.records.push(record('c'))
  assert.deepEqual(k.take(5), [])
  assert.deepEqual(k.take(11), ['c'])
})

test('recovered, acknowledged and info records are not told; one failing again is', (it) => {
  const k = kit(it)
  k.records = [record('a')]
  k.take()
  k.records = [record('a', undefined, { recoveredAt: '2026-10-06T18:00:00Z' }), record('b', undefined, { acknowledged: true }),
    record('c', undefined, { severity: 'info' })]
  assert.deepEqual(k.take(), [])
  k.records = [record('a', '2026-10-06T19:00:00Z', { recoveredAt: '2026-10-06T18:00:00Z' })]
  assert.deepEqual(k.take(), ['a'])
})

test('nothing is told while the health check is red, and what recovered meanwhile never', (it) => {
  const k = kit(it)
  k.records = [record('a')]
  k.take()
  const health = (green) => writeFileSync(join(k.dir, 'state', 'health.json'), JSON.stringify({ green, at: '2026-10-06T21:00:00' }))
  health(false)
  k.records = [record('a'), record('b'), record('c')]
  assert.deepEqual(k.take(), [])
  health(true)
  k.records = [record('a'), record('b', undefined, { recoveredAt: '2026-10-06T18:00:00Z' }), record('c')]
  assert.deepEqual(k.take(), ['c'])
})

test("a batch given back is new again; records are acknowledged through PR Watch's command, none without it", (it) => {
  const k = kit(it)
  k.taken('b')
  untake(k.world(), ['b'])
  assert.deepEqual(k.take(1), ['b'])
  k.calls = []
  assert.equal(ack(k.world(), ['z', 'y']), 2)
  assert.deepEqual(k.calls, [['errors-ack', 'z', 'y']])
  const none = { ...k.world(), ctl: () => ({ code: 2, out: '' }) }
  assert.equal(records(none), null)
  assert.equal(ack(none, ['a']), 0)
})

test('each record taken is kept as taken, with no outcome yet', (it) => {
  const k = kit(it)
  k.taken('a', 'b')
  assert.deepEqual(k.store().map((e) => [e.id, e.message, e.failingSince, e.taken, e.outcome]),
    [['a', 'record a', '2026-10-06T17:00:00Z', '2026-10-06T21:00:00', null],
      ['b', 'record b', '2026-10-06T17:00:00Z', '2026-10-06T21:00:00', null]])
  assert.deepEqual(k.list().map((r) => [r.status, r.done]), [['being looked at', false], ['being looked at', false]])
})

test('--outcome records the triage\'s word and refuses a kind or a record it does not know', (it) => {
  const k = kit(it)
  k.taken('a')
  assert.equal(k.cli('--outcome', 'a', 'bug', TITLE), '')
  assert.deepEqual(k.store()[0].outcome, { kind: 'bug', text: TITLE, title: TITLE, at: '2026-10-06T21:00:00' })
  assert.match(k.cli('--outcome', 'a', 'maybe', 'x'), /^FAILED errorwatch --outcome: the kind is one of .* not 'maybe'/)
  assert.equal(k.cli('--outcome', 'zz', 'network', 'x'), 'FAILED errorwatch --outcome: no record zz was taken')
  assert.match(k.cli('--outcome', 'a', 'back', AGAIN), /\(one that came back: --back\)$/)
})

test('--settle acknowledges what has an outcome and gives back what has none', (it) => {
  const k = kit(it)
  k.taken('a', 'b', 'c')
  k.cli('--outcome', 'a', 'bug', TITLE)
  k.cli('--outcome', 'b', 'network', 'GitHub did not answer')
  assert.equal(k.cli('--settle', 'a', 'b', 'c'), '1 bug queued, 1 network, 1 with no outcome: again in the next batch')
  assert.deepEqual(k.calls.at(-1), ['errors-ack', 'a', 'b'])
  assert.deepEqual(k.take(11), ['c'])
})

test('--untake with no ids gives back what a stopped loop was triaging', (it) => {
  const k = kit(it)
  k.taken('a', 'b')
  k.cli('--outcome', 'a', 'known', 'the nightly restart')
  k.cli('--untake')
  assert.deepEqual(k.list().map((r) => [r.id, r.status]), [['a', 'done'], ['b', 'again in the next batch']])
  assert.deepEqual(k.take(1), ['b'])
})

test('one given back and closed in PR Watch meanwhile is settled as gone', (it) => {
  const k = kit(it)
  k.taken('a')
  untake(k.world(), ['a'])
  k.records = [record('a', undefined, { acknowledged: true })]
  assert.deepEqual(k.take(1), [])
  assert.equal(k.store()[0].outcome.kind, 'gone')
})

test('a record failing again is a new entry, the old one kept', (it) => {
  const k = kit(it)
  k.taken('a')
  k.cli('--outcome', 'a', 'network', 'x')
  k.records = [record('a', '2026-10-06T21:05:00Z')]
  assert.deepEqual(k.take(11), ['a'])
  assert.deepEqual(k.list().map((r) => [r.failingSince, r.status]),
    [['2026-10-06T21:05:00Z', 'being looked at'], ['2026-10-06T17:00:00Z', 'done']])
})

test('--clear takes one finished record out, --clear-done every finished one, --clear-shown what the board saw finished', (it) => {
  const k = kit(it)
  k.taken('a', 'b', 'c', 'd')
  k.cli('--outcome', 'a', 'network', 'x')
  k.cli('--outcome', 'b', 'already', TITLE)
  k.cli('--outcome', 'c', 'bug', TITLE)                       // queued, not fixed: not finished
  assert.equal(k.cli('--clear', 'c'), '0')
  assert.equal(k.cli('--clear', 'a'), '1')
  assert.deepEqual(k.store().map((e) => e.id), ['b', 'c', 'd'])
  assert.equal(k.cli('--clear-done'), '1')
  assert.deepEqual(k.store().map((e) => e.id), ['c', 'd'])
  assert.equal(k.cli('--clear-shown', 'c', 'd'), '1')          // landed from the cloud: the board says fixed; d still looked at
  assert.deepEqual(k.store().map((e) => e.id), ['d'])
})

test('each record taken has the version it happened on: its own, else the one installed then', (it) => {
  const k = kit(it)
  k.take(-30)
  k.records = [record('a'), record('b', '2026-10-06T12:00:00Z'), record('c', '2026-10-06T07:00:00Z'),
    record('d', undefined, { version: 'v1.150.0' })]
  assert.deepEqual(take(k.world()).map((r) => r.version), ['v1.156.3', 'v1.156.0', 'v1.155.0', 'v1.150.0'])
  assert.deepEqual(k.store().map((e) => e.version), ['v1.156.3', 'v1.156.0', 'v1.155.0', 'v1.150.0'])
  rmSync(k.actions)
  assert.equal(versionOf(record('e'), updatesOf('')), null)   // nothing tells
})

test('versions compare by their numbers', () => {
  assert.ok(holds('v1.156.10', 'v1.156.9'))
  assert.ok(holds('v1.156.3', 'v1.156.3'))
  assert.ok(holds('v1.156', 'v1.156.0'))
  assert.ok(!holds('v1.99.0', 'v1.100.0'))
  assert.ok(!holds(null, 'v1.100.0'))
})

test("one on the fix's version or later came back: its item opens with that fix and is queued", (it) => {
  const k = kit(it)
  k.taken('a')                                                // failing at 17:00 UTC: on v1.156.3
  const item = join(k.dir, 'error-a.item')
  writeFileSync(item, ITEM)
  assert.equal(k.cli('--back', 'a', item, 'v1.156.0', 'abcdef1234567', FIX), QUEUED)
  assert.deepEqual(k.queued, [['error-a', `**${AGAIN}** *(S · bug)* Came back after ${FIX} (v1.156.0), commit abcdef1: ` +
    'start from why that fix did not hold. The record says a step was refused: git log.\n']])
  assert.deepEqual(k.store()[0].outcome, { kind: 'back', text: AGAIN, title: AGAIN, at: '2026-10-06T21:00:00', fix: FIX,
    fixedIn: 'v1.156.0', commit: 'abcdef1234567' })
  const e = k.store()[0]
  assert.deepEqual(status(e, follow([e], [`2026-10-06 21:10 [bugs] start: ${AGAIN}`], [])), ['building', false, ''])
  assert.equal(k.cli('--settle', 'a'), '1 came back')
})

test('one from before the fix is not back: nothing queued, nothing recorded; nor one on no known version', (it) => {
  const k = kit(it)
  k.taken('a')
  const item = join(k.dir, 'error-a.item')
  writeFileSync(item, ITEM)
  assert.equal(k.cli('--back', 'a', item, 'v1.157.0', 'abcdef1', FIX),
    'FAILED not back: record a happened on v1.156.3, not on v1.157.0 or later; record it already or known')
  assert.equal(readFileSync(item, 'utf8'), ITEM)
  assert.deepEqual([k.queued, k.store()[0].outcome], [[], null])
  const w = k.world()
  w.saveStore([{ ...k.store()[0], version: null }])
  assert.match(k.cli('--back', 'a', item, 'v1.150.0', 'abcdef1', FIX), /happened on a version nothing tells/)
})

test('a queue-add that fails records nothing, and the item opens once when tried again', (it) => {
  const k = kit(it)
  k.taken('a')
  k.added = { code: 1, said: 'not queued: its first line does not begin with its bold title' }
  const item = join(k.dir, 'error-a.item')
  writeFileSync(item, ITEM)
  assert.match(k.cli('--back', 'a', item, 'v1.156.0', 'abcdef1', FIX), /^FAILED errorwatch --back: not queued: not queued: its first/)
  assert.equal(k.store()[0].outcome, null)
  const once = readFileSync(item, 'utf8')
  assert.equal(opened(once, opening(FIX, 'v1.156.0', 'abcdef1')), once)
})

// How far a queued bug got, from the bug runner's lines
const entry = (taken = '2026-10-06T21:00:00') => ({ id: 'a', taken, outcome: { kind: 'bug', text: TITLE, title: TITLE, at: taken } })
const statusOf = (...lines) => status(entry(), follow([entry()], lines, [])).slice(0, 2)

test("a queued bug is followed through the bug runner's lines, only its lines after it was taken", () => {
  const start = `2026-10-06 21:10 [bugs] start: ${TITLE}`
  const ready = `2026-10-06 21:20 [bugs]   build session: READY abcdef1234 ${TITLE} · 1.00 M units since x (40 replies)`
  const nothing = '2026-10-06 21:22 [bugs]   nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)'
  const parked = `2026-10-06 21:30 [bugs]   parked "${TITLE}": it still does not parse after a fix session (Waiting for the maintainer)`
  assert.deepEqual(statusOf(), ['queued', false])
  assert.deepEqual(statusOf(start), ['building', false])
  assert.deepEqual(statusOf(start, ready, '2026-10-06 21:21 [bugs]   pushed abcdef1 to main'), ['shipping', false])
  assert.deepEqual(statusOf(start, ready, '2026-10-06 21:21 [bugs] start: Another bug. (while the item before is tested)',
    '2026-10-06 21:24 [bugs]   released v1.88.1'), ['fixed in v1.88.1', true])
  assert.deepEqual(statusOf(start, ready, nothing), ['pushed', false])
  assert.deepEqual(statusOf(start, ready, nothing, '2026-10-06 22:00   released v1.89.0'), ['fixed in v1.89.0', true])
  assert.deepEqual(statusOf(start, '2026-10-06 21:12 [bugs] stopping: the build session did not finish'), ['queued', false])
  assert.deepEqual(statusOf(start, ready, parked), ['parked', true])
  assert.deepEqual(statusOf(`2026-10-06 20:10 [bugs] start: ${TITLE}`), ['queued', false])        // before: another
  assert.deepEqual(statusOf(`2026-10-06 21:10 start: ${TITLE}`), ['queued', false])               // the feature runner's
  assert.deepEqual(statusOf(`2026-10-06 21:10 [bugs] start: ${TITLE.slice(0, -1)}`), ['building', false])   // its . or not
})

// A bug dropped and queued again under a new title (2026-10-13: api #196's two errors said "bug queued" for ever)
const OLD = 'A long message from your session still reaches the review.'
const NEW = 'A review or a message from your session starts.'
const SHIP = [`2026-10-06 21:40 [bugs] start: ${NEW}`, `2026-10-06 21:50 [bugs]   build session: READY abcdef1234 ${NEW} · 1.00 M`,
  '2026-10-06 21:55 [bugs]   released v1.152.2']
const dropped = (...queued) => `2026-10-06 21:29 [bugs] WORK.md: queued dropped ${OLD.slice(0, -1)}; ${queued.join('; ')}`

function inbox(k) {
  const file = (name, text, at = null, folder = 'done') => {
    mkdirSync(join(k.inbox, folder), { recursive: true })
    const path = join(k.inbox, folder, name)
    writeFileSync(path, text)
    if (at !== null) utimesSync(path, at, at)
  }
  const followed = async (...lines) => {
    const e = { id: 'a', taken: '2026-10-06T21:00:00', outcome: { kind: 'bug', text: OLD, title: OLD, at: 'x' } }
    return status(e, follow([e], lines, await requeuedIn(k.inbox)))
  }
  return { file, followed }
}

test('a drop and its same-named item follow the new title to its release; --list and --clear-done say the same', async (it) => {
  const k = kit(it)
  const { file, followed } = inbox(k)
  file('remove-tmux-long.txt', OLD.slice(0, -1) + '\n')
  file('02-tmux-long.item', `**${NEW}** *(S · bug)* Why.\n`)
  file('03-other.item', '**Another bug.** *(S · bug)* x\n')
  assert.deepEqual(await followed(dropped(NEW, 'Another bug.')), ['queued', false, NEW.slice(0, -1)])
  assert.deepEqual(await followed(dropped(NEW, 'Another bug.'), ...SHIP), ['fixed in v1.152.2', true, NEW.slice(0, -1)])
  k.log = [dropped(NEW), ...SHIP]
  k.requeued.push(...(await requeuedIn(k.inbox)))
  k.world().saveStore([{ id: 'a', taken: '2026-10-06T21:00:00', outcome: { kind: 'bug', text: OLD, title: OLD, at: 'x' } }])
  assert.deepEqual(k.list().map((r) => [r.status, r.done, r.queuedAs]), [['fixed in v1.152.2', true, NEW.slice(0, -1)]])
  assert.equal(k.cli('--clear-done'), '1')
})

test('a drop and an item of another name written in the same moment; a drop alone is dropped', async (it) => {
  const k = kit(it)
  const { file, followed } = inbox(k)
  const at = new Date(2026, 9, 6, 21, 27).getTime() / 1000
  file('remove-worktree-read.txt', OLD.slice(0, -1), at)
  file('08-fix-sent.item', `**${NEW}** *(M · bug)* x`, at)
  file('01-later.item', '**Another bug.** *(S · bug)* x', at + 3600)
  assert.deepEqual(await followed(dropped('Another bug.', NEW), ...SHIP), ['fixed in v1.152.2', true, NEW.slice(0, -1)])
  assert.deepEqual(await followed(dropped('Another bug.')), ['dropped', true, ''])   // not in that change
})

test('a drop of another title, or before it was taken, changes nothing; one queued again as it was, or the old item named like its removal, is no new title', async (it) => {
  const k = kit(it)
  const { file, followed } = inbox(k)
  assert.deepEqual(await followed('2026-10-06 21:29 [bugs] WORK.md: queued dropped Something else; Another bug.',
    `2026-10-06 21:40 [bugs] start: ${OLD}`), ['building', false, ''])
  assert.deepEqual(await followed(dropped('x').replace('21:29', '20:29')), ['queued', false, ''])
  file('remove-a.txt', OLD.slice(0, -1))
  file('01-a.item', `**${OLD}**`)
  assert.deepEqual(await followed(dropped(OLD)), ['queued', false, ''])
  rmSync(join(k.inbox, 'done', '01-a.item'))
  file('remove-tell.txt', 'A long message')                 // a short title start is enough
  file('30-tell.item', `**${OLD}** *(S · bug)* x`)
  file('02-tell-again.item', `**${NEW}** *(S · bug)* x`)
  assert.deepEqual(await followed(`2026-10-06 21:29 [bugs] WORK.md: queued dropped A long message; ${NEW}`),
    ['queued', false, NEW.slice(0, -1)])
})

test("the groom's removal comes with no item; a change not yet in done/ is read in the inbox; dropped twice, the last title",
  async (it) => {
    const k = kit(it)
    const { file, followed } = inbox(k)
    file('remove-groom-a-long.txt', OLD.slice(0, -1))
    file('02-x.item', `**${NEW}**`)
    assert.deepEqual(await followed(dropped(NEW)), ['dropped', true, ''])
    file('remove-tmux-long.txt', OLD.slice(0, -1), null, '')
    file('02-tmux-long.item', `**${NEW}**`, null, '')
    assert.deepEqual(await followed(dropped(NEW)), ['queued', false, NEW.slice(0, -1)])
    const last = 'Long messages reach the review whole.'
    file('remove-b.txt', NEW)
    file('01-b.item', `**${last}**`)
    const ship = SHIP.map((l) => l.replaceAll(NEW, last))
    assert.deepEqual(await followed(dropped(NEW), `2026-10-06 21:35 [bugs] WORK.md: queued dropped ${NEW}; ${last}`, ...ship),
      ['fixed in v1.152.2', true, last.slice(0, -1)])
  })

test('landed, sizeKind, folderItems, and requeues read dev/queue/<lane>/ and migrated-<lane>.txt', async () => {
  const files = {
    '/t/queue/migrated-app.txt': 'migrated\n',
    '/t/queue/migrated-bugs.txt': 'migrated\n',
    '/t/queue/bugs/01-bug.item': '**A bug in the folder.** *(M · bug)* Error record: 1247a2c96ec2.\n',
    '/t/inbox/bugs/done/remove-old.txt': 'Old bug title\n',
  }
  const mtimes = {
    '/t/inbox/bugs/done/remove-old.txt': 1000,
    '/t/queue/bugs/01-bug.item': 1000,
  }
  const io = {
    tools: '/t', state: '/t/state', work: '', home: '/h', now: NOW,
    read: async (p) => files[p] ?? null,
    stat: async (p) => (p in files ? { kind: 'file', size: files[p].length, mtimeMs: mtimes[p] ?? 1000 } : null),
    list: async (dir) => Object.keys(files).filter((k) => k.startsWith(dir + '/') && !k.slice(dir.length + 1).includes('/'))
      .map((k) => ({ name: k.slice(dir.length + 1), kind: 'file', size: files[k].length, mtimeMs: mtimes[k] ?? 1000 })),
    run: async (argv) => ({ code: 0, out: argv.includes('show') ? '# WORK\n' : '', stdout: argv.includes('show') ? '# WORK\n' : '', stderr: '' }),
  }
  const f = {
    repo: '/r', queue: '/t/queue', inbox: '/t/inbox', bugsInbox: '/t/inbox/bugs', testsInbox: '/t/inbox/tests',
    work: '', workMd: '/t/work.md', flaky: '/t/state/flaky.log', at: (n) => `/t/state/${n}`, workDir: (n) => `/w/${n}`,
  }
  assert.deepEqual(await folderItems(io, f, 'app'), [])
  assert.equal(await folderItems(io, f, 'tests'), null)
  assert.deepEqual(await sizeKind(io, 'A bug in the folder.', 'pr-watch-bugs'), ['M', 'bug'])
  const open = new Map([
    ['A bug in the folder', { taken: 1000, ids: [], queued: true }],
    ['Gone bug', { taken: 1000, ids: [], queued: true }],
  ])
  const res = await landed(io, open)
  assert.equal(res.get('A bug in the folder'), undefined)
  assert.equal(res.get('Gone bug'), 'dropped')
  const req = await requeues(io, '/t/inbox/bugs')
  assert.deepEqual(req, [{ start: 'Old bug title', titles: ['A bug in the folder'] }])
})


const RUNNER = (id = 'runner-aaaaaaaaaaaa', more = {}) => ({ id, severity: 'error', source: 'Tests runner', message: 'inbox not applied: x',
  detail: null, link: null, failingSince: '2026-10-06T20:00:00', firstSeen: 'k', count: 1, lane: 'tools', ...more })

test('a runner error is taken once, not again on a second read', (it) => {
  const k = kit(it)
  k.take(-30)                                       // the first run notes nothing
  k.runner = [RUNNER()]
  assert.deepEqual(k.take(), ['runner-aaaaaaaaaaaa'])
  assert.deepEqual(k.take(11), [])                  // read again 11 min later: told already
  const [e] = k.store()
  assert.deepEqual([e.id, e.source, e.lane, e.failingSince], ['runner-aaaaaaaaaaaa', 'Tests runner', 'tools', '2026-10-06T20:00:00'])
  k.runner = []
  assert.deepEqual(k.take(22), [])
})

test('a runner error given back and gone from the board is settled as gone, not left open', (it) => {
  const k = kit(it)
  k.take(-30)
  k.runner = [RUNNER()]
  k.take()
  untake(k.world(), ['runner-aaaaaaaaaaaa'])
  k.runner = []
  take(k.world(11))
  assert.equal(k.store()[0].outcome.kind, 'gone')
})

test('settle acknowledges no runner- id in PR Watch', (it) => {
  const k = kit(it)
  k.take(-30)
  k.records = [record('r1')]
  k.runner = [RUNNER()]
  assert.deepEqual(k.take(), ['r1', 'runner-aaaaaaaaaaaa'])
  k.cli('--outcome', 'r1', 'network', 'x')
  k.cli('--outcome', 'runner-aaaaaaaaaaaa', 'bug', 'A title.')
  k.calls.length = 0
  assert.equal(k.cli('--settle', 'r1', 'runner-aaaaaaaaaaaa'), '1 network, 1 bug queued')
  assert.deepEqual(k.calls.filter((c) => c[0] === 'errors-ack'), [['errors-ack', 'r1']])
  k.calls.length = 0
  k.cli('--settle', 'runner-aaaaaaaaaaaa')
  assert.deepEqual(k.calls, [])                     // only runner ids: PR Watch is not asked
})

test('--lines prints a record\'s dev line once', (it) => {
  const k = kit(it)
  k.take(-30)
  k.runner = [RUNNER()]
  k.take()
  assert.equal(k.cli('--lines', 'runner-aaaaaaaaaaaa'), '')          // no outcome yet: no line
  k.cli('--outcome', 'runner-aaaaaaaaaaaa', 'bug', 'The inbox applies a tree.')
  assert.equal(k.cli('--lines', 'runner-aaaaaaaaaaaa'), 'Error: Tests runner: inbox not applied: x. Queued: tools bug "The inbox applies a tree.".')
  assert.equal(k.cli('--lines', 'runner-aaaaaaaaaaaa'), '')          // told: not again
  assert.equal(k.store()[0].toldDev.length > 0, true)
})

test('a board that cannot be read closes nothing; a stop lasting into the next day is not taken again; one gone and back is news', (it) => {
  const k = kit(it)
  k.take(-30)
  k.runner = [RUNNER()]
  k.take()
  untake(k.world(), ['runner-aaaaaaaaaaaa'])
  k.runner = null                                   // the board's read failed
  take(k.world(11))
  assert.equal(k.store()[0].outcome, null)
  k.runner = [RUNNER('runner-aaaaaaaaaaaa', { failingSince: '2026-10-07T09:15:00' })]   // the same stop, a day later
  assert.deepEqual(k.take(22), ['runner-aaaaaaaaaaaa'])   // it was given back: it comes again, once
  assert.deepEqual(k.take(33), [])
  k.runner = [RUNNER('runner-aaaaaaaaaaaa', { failingSince: '2026-10-08T09:15:00' })]
  assert.deepEqual(k.take(44), [])                  // the same key, a day later: no new failure
  k.runner = []
  k.take(55)
  k.runner = [RUNNER()]                             // gone, then back
  assert.deepEqual(k.take(66), ['runner-aaaaaaaaaaaa'])
})
