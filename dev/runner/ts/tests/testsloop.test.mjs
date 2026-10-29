// The tests job's loop (runner/ts/testsloop.ts) on a made-up world: Stop ends it, a tag tested already or none is idle,
// Pause holds a new tag (the tests job's own Pause too) and Resume tests the newest, a release's changed files' tests
// (one feature's, every test but the pictures, none), the night's full suite once, a release that passed or failed
// (its failures queued, a newer release out or not), a run the Mac slept through again at once, a release not
// checked out (untested, tried again) or checked out once a stale lock is gone, a step after the suite that fails, a
// ticket session that waits for the Mac (no run starts, a run stopped runs again after), a nap between looks, a start
// again on new files once its code changed (never mid-run). The bash
// side: testsreal.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { testsJob, testsLook } from '../testsloop.ts'
import { testsWorld } from '../testsworld.mjs'
import { POLL } from '../macwait.ts'
import { NAP } from '../waits.ts'
import { folders } from '../world.mjs'
import { asked, WAITS } from './mackit.mjs'
import { tempDir } from './tempdir.mjs'

const D = '-'.repeat(70)
const E = '='.repeat(70)
const PASSED = ['ALL CHECKS PASSED (Ran 900 tests)']
// A full run where test_a failed; its rerun alone failed too
const FAILED = ['== tests', E, 'FAIL: test_a (tests.test_x.A)', D, 'Traceback (most recent call last):', 'AssertionError: no',
  '', '== failed: test_x', 'Ran 900 tests in 500s', 'SOME CHECKS FAILED']
const AGAIN = [...FAILED.slice(0, 7), 'Ran 1 test in 1s', 'SOME CHECKS FAILED']

const NIGHT = new Date(2026, 9, 7, 3, 0)            // the night's run of the day: done at 03:00
const EVERY = ['test_a', 'test_pages', 'errors.tests.test_plugin']
const PAGES = ['Colours', 'Pages', 'Pictures']

// A made-up world: the tags it gives one after another (the last stays), the runs' outputs (none left: passed), the
// sleep each run held, Stop pressed after <stopAfter> naps, what each checkout says (none left: done) and the lock,
// the clock, when the night's run ended, the files changed since the last tag tested (null: git could not tell) and
// tests/changed.py's names for them, the release changed runs count from (base); what it said, the tests job's steps
// and the kind of each run, the runs (their jobs, then their names), the naps, the items, the tag tested last (done),
// the release counted from now (from), the lock removed
function world({ tags = ['v1.2.0'], tested = '', paused = false, stopped = false, runs = [], slept = [], stopAfter = 0,
  gits = [], macs = [], lock = null, now = new Date(2026, 9, 7, 14, 41), night = NIGHT, files = ['bin/errors/model.py'],
  mapped = ['errors.tests.test_plugin'], base = '', codes = ['c1'] } = {}) {
  const w = {
    said: [], steps: [], kinds: [], ran: [], naps: [], added: [], done: tested, unlocked: false, night, from: base, agains: 0,
    now: () => now,
    queue: () => '',
    add: (item) => (w.added.push(item), { ok: true, said: 'bugs place 1 of 1' }),
    say: (line) => w.said.push(line),
    testsJob: (step, tag, detail) => {
      if (step === 'running') w.kinds.push(detail)
      w.steps.push([step, tag, step === 'running' ? '' : detail].filter(Boolean).join(' '))
    },
    flakyLog: () => '',
    flaky: () => {},
    checkout: () => gits.shift() ?? '',
    indexLock: () => lock,
    unlock: () => { w.unlocked = true },
    suiteLog: (sha) => `/s/suite-${sha.slice(0, 7)}.log`,
    run: (names, jobs) => (w.ran.push([jobs, ...names].join(' ')), runs.shift() ?? PASSED),
    changedSince: (from, sha) => (w.since = [from, sha], files),
    covering: () => mapped,
    everyTest: () => EVERY,
    base: () => w.from,
    counted: (tag) => { w.from = tag },
    pageClasses: () => PAGES,
    nightRan: () => w.night,
    ranTheNight: (at) => { w.night = at },
    seconds: () => 0,
    slept: () => slept.shift() ?? 0,
    stopped: () => stopped,
    paused: () => paused,
    macs,
    macWaits: () => asked(w.macs),
    newestTag: () => (tags.length > 1 ? tags.shift() : tags[0] ?? ''),
    commitOf: (tag) => 'c0ffee0' + tag,
    testedTag: () => w.done,
    tested: (tag) => { w.done = tag },
    nap: (s) => {
      w.naps.push(s)
      if (w.naps.length >= stopAfter) stopped = true
    },
    code: () => (codes.length > 1 ? codes.shift() : codes[0]),   // the stamps one after another (the last stays)
    again: () => { w.agains++ },
    scans: 0,                                       // the SonarQube look (sonar.ts): a scan of a made-up main
    mainCommit: () => 'm1',
    seen: () => ({ keys: [], commit: 'm0', at: '' }),
    saveSeen: () => {},
    scan: () => (w.scans++, {}),
    issues: () => [],
    maintainability: () => 0,
    messages: () => [],
    markFalse: () => {},
    sonarLine: () => {},
    vendorFiles: () => ({ listed: [], files: [] }),   // the bundled files' look (vendored.ts): nothing there
    osv: () => ({ missing: true }),
  }
  return w
}

test('Stop ends it: off, and said', async () => {
  const w = world({ stopped: true })
  assert.equal(await testsLook(w), 'stopped')
  assert.deepEqual(w.steps, ['off'])
  assert.deepEqual(w.said, ['tests: stopped by you'])
})

test('no release, or the newest tested already: idle', async () => {
  for (const w of [world({ tags: [] }), world({ tested: 'v1.2.0' })]) {
    assert.equal(await testsLook(w), 'nap')
    assert.deepEqual([w.steps, w.said], [['idle'], []])
  }
})

test('paused: a new release waits for Resume, untested', async () => {
  const w = world({ paused: true })
  assert.equal(await testsLook(w), 'nap')
  assert.deepEqual([w.steps, w.said, w.done], [['paused v1.2.0'], [], ''])
})

test('at Resume the newest release is tested: the ones out while it was paused are covered by it', async () => {
  const w = world({ tags: ['v1.2.0', 'v1.2.3'], paused: true })
  assert.equal(await testsLook(w), 'nap')
  w.paused = () => false                            // Resume
  assert.equal(await testsLook(w), 'nap')
  assert.deepEqual([w.steps, w.done], [['paused v1.2.0', 'running v1.2.3', 'passed v1.2.3'], 'v1.2.3'])
})

test("the tests job's own Pause holds it, as the top line's does; a runner's own does not", (it) => {
  const t = tempDir(it, 'testspause')
  const s = join(t, 'state')
  mkdirSync(s)
  const w = testsWorld({ ...folders({ HOME: t }), t, s, log: join(s, 'queue.log') })
  const held = (name) => {
    writeFileSync(join(s, name), '2026-10-15T03:18:00\n')
    const paused = w.paused()
    rmSync(join(s, name))
    return paused
  }
  assert.deepEqual([w.paused(), held('PAUSED-tests'), held('PAUSED'), held('PAUSED-bugs')], [false, true, true, false])
})

test('a release that passes: its run said, passed, tested', async () => {
  const w = world()
  assert.equal(await testsLook(w), 'nap')
  assert.deepEqual(w.said, ["tests v1.2.0: the full suite, the night's run, beside the builds",
    '  suite c0ffee0: ALL CHECKS PASSED (Ran 900 tests) · 0 min', 'tests v1.2.0: passed'])
  assert.deepEqual(w.steps, ['running v1.2.0', 'passed v1.2.0'])
  assert.equal(w.done, 'v1.2.0')
})

test('a release touching one feature runs only its tests, at 4 jobs; the night stays done', async () => {
  const w = world({ tags: ['v1.2.1'], tested: 'v1.2.0' })
  assert.equal(await testsLook(w), 'nap')
  assert.deepEqual(w.since, ['v1.2.0', 'c0ffee0v1.2.1'])
  assert.deepEqual([w.ran, w.kinds], [['4 errors.tests.test_plugin'], ['changed']])
  assert.deepEqual(w.said.slice(0, 2), ["tests v1.2.1: the changed files' tests (1 file since v1.2.0), beside the builds",
    '  changed tests c0ffee0: ALL CHECKS PASSED (Ran 900 tests) · 0 min'])
  assert.deepEqual([w.done, w.night], ['v1.2.1', NIGHT])
})

test('a release touching a file no test covers runs every test but the pictures; one no test covers runs none', async () => {
  const all = world({ tags: ['v1.2.1'], tested: 'v1.2.0', files: ['bin/new.py', 'README.md'], mapped: ['ALL'] })
  await testsLook(all)
  assert.deepEqual(all.ran, ['4 test_a test_pages.Colours test_pages.Pages errors.tests.test_plugin'])
  assert.equal(all.said[0], "tests v1.2.1: the changed files' tests (2 files since v1.2.0, one maps to no test: every " +
    'test but the pictures), beside the builds')
  const pages = world({ tags: ['v1.2.1'], tested: 'v1.2.0', mapped: ['test_pages', 'test_a'] })
  await testsLook(pages)
  assert.deepEqual(pages.ran, ['4 test_pages.Colours test_pages.Pages test_a'])
  const none = world({ tags: ['v1.2.1'], tested: 'v1.2.0', files: ['dev/README.md'], mapped: [] })
  await testsLook(none)
  assert.deepEqual([none.ran, none.steps, none.done], [[], ['running v1.2.1', 'passed v1.2.1'], 'v1.2.1'])
  const lost = world({ tags: ['v1.2.1'], tested: 'v1.2.0', files: null })      // the last tag gone: git cannot tell
  await testsLook(lost)
  assert.deepEqual(lost.ran, ['4 test_a test_pages.Colours test_pages.Pages errors.tests.test_plugin'])
  const gone = world({ tags: ['v1.2.1'], tested: 'v1.2.0', files: ['tests/test_gone.py'], mapped: ['test_gone'] })
  await testsLook(gone)                                   // a test file the release deleted: no load error, no bug item
  assert.deepEqual([gone.ran, gone.steps.at(-1)], [[], 'passed v1.2.1'])
})

test("the night's run: from 02:00 the full suite once, pictures in it, on the newest release even if tested", async () => {
  const before = world({ tags: ['v1.2.0'], tested: 'v1.2.0', now: new Date(2026, 9, 8, 1, 59) })
  assert.equal(await testsLook(before), 'nap')
  assert.deepEqual([before.ran, before.steps], [[], ['idle']])
  const w = world({ tags: ['v1.2.0'], tested: 'v1.2.0', now: new Date(2026, 9, 8, 2, 0) })
  assert.equal(await testsLook(w), 'nap')
  assert.deepEqual([w.ran, w.kinds, w.night], [['4'], ['nightly'], new Date(2026, 9, 8, 2, 0)])
  assert.equal(w.said[0], "tests v1.2.0: the full suite, the night's run, beside the builds")
  assert.equal(await testsLook(w), 'nap')                 // once: the next look waits for a release
  assert.deepEqual([w.ran.length, w.steps.at(-1)], [1, 'idle'])
  const next = world({ tags: ['v1.2.1'], tested: 'v1.2.0', now: new Date(2026, 9, 8, 2, 30) })   // a release waits
  await testsLook(next)
  assert.deepEqual([next.ran, next.done], [['4'], 'v1.2.1'])
})

test("the night's run waits for Resume, and a run the Mac slept through leaves it due", async () => {
  const paused = world({ tested: 'v1.2.0', paused: true, now: new Date(2026, 9, 8, 3, 0) })
  assert.equal(await testsLook(paused), 'nap')
  assert.deepEqual([paused.ran, paused.steps, paused.night], [[], ['paused v1.2.0'], NIGHT])
  const slept = world({ tested: 'v1.2.0', runs: [FAILED], slept: [0, 3600], now: new Date(2026, 9, 8, 3, 0) })
  assert.equal(await testsLook(slept), 'again')
  assert.equal(slept.night, NIGHT)
})

test('a release that fails: what still fails alone is queued as a bug item', async () => {
  const w = world({ runs: [FAILED, AGAIN] })
  assert.equal(await testsLook(w), 'nap')
  assert.deepEqual(w.steps, ['running v1.2.0', 'failed v1.2.0', 'failed v1.2.0 test_x.A.test_a', 'queued v1.2.0 test_x.A.test_a'])
  assert.deepEqual(w.added.map((i) => i.title), ['test_x.A.test_a fails on v1.2.0.'])
  assert.equal(w.said.at(-1), '  tests v1.2.0: test_x.A.test_a: bugs place 1 of 1')
  assert.equal(w.done, 'v1.2.0')
})

test('a newer release out while it ran: its failures are queued all the same', async () => {
  const w = world({ tags: ['v1.2.0', 'v1.2.1'], runs: [FAILED, AGAIN] })
  await testsLook(w)
  assert.deepEqual(w.added.map((i) => i.title), ['test_x.A.test_a fails on v1.2.0.'])
  assert.deepEqual([w.steps.at(-1), w.done], ['queued v1.2.0 test_x.A.test_a', 'v1.2.0'])
})

test('the same test failing in a second run is queued once', async () => {
  const w = world({ tags: ['v1.2.0', 'v1.2.1'], runs: [FAILED, AGAIN] })
  await testsLook(w)
  const queued = w.added[0]
  const again = world({ runs: [FAILED, AGAIN] })
  again.queue = () => queued.text                   // the first run's item is in the queue
  await testsLook(again)
  assert.deepEqual(again.added, [])
  assert.equal(again.said.at(-1), '  tests v1.2.0: test_x.A.test_a already queued')
})

test("the newer release's changed run counts its files from the failed one: its failures are queued already", async () => {
  const w = world({ tags: ['v1.2.1', 'v1.2.2', 'v1.2.2'], tested: 'v1.2.0', base: 'v1.2.0', runs: [FAILED, AGAIN] })
  await testsLook(w)                                      // v1.2.1 fails, v1.2.2 is out: queued, counted
  assert.deepEqual([w.done, w.from], ['v1.2.1', 'v1.2.1'])
  await testsLook(w)
  assert.deepEqual(w.since, ['v1.2.1', 'c0ffee0v1.2.2'])
  assert.equal(w.said.find((l) => l.startsWith('tests v1.2.2: ')), "tests v1.2.2: the changed files' tests (1 file since " +
    'v1.2.1), beside the builds')
  assert.deepEqual([w.done, w.from], ['v1.2.2', 'v1.2.2'])
  const queued = world({ tags: ['v1.2.1'], tested: 'v1.2.0', base: 'v1.2.0', runs: [FAILED, AGAIN] })
  await testsLook(queued)                                 // queued as bug items: counted from it on
  assert.deepEqual([queued.added.length, queued.from], [1, 'v1.2.1'])
})

test('a run the Mac slept through: no bugs, not tested, the same tag again at once', async () => {
  const w = world({ runs: [FAILED], slept: [0, 3600] })
  assert.equal(await testsLook(w), 'again')
  assert.deepEqual([w.added, w.done, w.steps], [[], '', ['running v1.2.0']])
})

const LOCKED = "fatal: Unable to create '/w/.git/index.lock': File exists."

test('a release that cannot be checked out: untested, idle, said once; the next look tries again and runs it', async () => {
  const w = world({ gits: [LOCKED, LOCKED], lock: { minutes: 60, held: true } })
  const told = new Set()
  assert.equal(await testsLook(w, told), 'nap')
  assert.deepEqual([w.steps, w.added, w.done, w.unlocked], [['idle'], [], '', false])
  assert.deepEqual(w.said, [`tests v1.2.0: no checkout, trying again: ${LOCKED}`])
  assert.equal(await testsLook(w, told), 'nap')           // still held: not said again
  assert.deepEqual([w.steps, w.said.length, w.done], [['idle', 'idle'], 1, ''])
  assert.equal(await testsLook(w, told), 'nap')           // its git ended: the suite runs
  assert.deepEqual([w.steps.slice(2), w.done], [['running v1.2.0', 'passed v1.2.0'], 'v1.2.0'])
  assert.equal(w.said[1], "tests v1.2.0: the full suite, the night's run, beside the builds")
})

test('a stale lock no git holds is removed, said, and the suite runs', async () => {
  const w = world({ gits: [LOCKED], lock: { minutes: 34, held: false } })
  assert.equal(await testsLook(w), 'nap')
  assert.equal(w.unlocked, true)
  assert.deepEqual(w.said.slice(0, 2), ['tests v1.2.0: removed an index.lock of 34 min in ../pr-watch-work/test that no git held',
    "tests v1.2.0: the full suite, the night's run, beside the builds"])
  assert.deepEqual([w.steps, w.done], [['running v1.2.0', 'passed v1.2.0'], 'v1.2.0'])
})

test('a step after the suite that fails (queue-add, the disk) leaves the tag tested: the suite never runs again', async () => {
  const w = world({ runs: [FAILED, AGAIN] })
  w.add = () => { throw new Error('ENOSPC') }
  await assert.rejects(() => testsLook(w), /ENOSPC/)
  assert.equal(w.done, 'v1.2.0')
})

test('the job: a nap of 2 min between looks, again at once after a sleep, until Stop', async () => {
  const w = world({ runs: [FAILED], slept: [0, 3600], stopAfter: 2 })
  await testsJob(w)
  assert.deepEqual(w.naps, [NAP, NAP])
  assert.equal(NAP, 120)
  assert.deepEqual(w.steps, ['running v1.2.0', 'running v1.2.0', 'passed v1.2.0', 'idle', 'off'])
})

test('the job says a release it cannot check out once, however many looks try it', async () => {
  const w = world({ gits: [LOCKED, LOCKED, LOCKED], lock: { minutes: 60, held: true }, stopAfter: 3 })
  await testsJob(w)
  assert.deepEqual(w.said, [`tests v1.2.0: no checkout, trying again: ${LOCKED}`, 'tests: stopped by you'])
  assert.deepEqual([w.naps.length, w.done], [3, ''])
})

test('checked out after all, then a run the Mac slept through, then no checkout again: said again, the run ends', async () => {
  const w = world({ gits: [LOCKED, '', LOCKED], lock: { minutes: 1, held: false }, runs: [FAILED], slept: [0, 3600] })
  const told = new Set()
  await testsLook(w, told)
  assert.equal(await testsLook(w, told), 'again')
  assert.equal(await testsLook(w, told), 'nap')
  assert.deepEqual(w.said.filter((l) => l.includes('no checkout')).length, 2)
  assert.equal(w.said.at(-1), `tests v1.2.0: no checkout, trying again: ${LOCKED}`)
})

test('a ticket session waits for the Mac: no run starts, said once; when it ends, "goes on" and the run starts', async () => {
  const w = world({ macs: [[WAITS], [WAITS], []] })
  const told = new Set()
  const hold = { said: '' }
  assert.equal(await testsLook(w, told, hold), 'hold')
  assert.equal(await testsLook(w, told, hold), 'hold')
  assert.deepEqual([w.ran, w.steps, w.done], [[], ['idle', 'idle'], ''])
  assert.deepEqual(w.said, ['tests: holds: ABC-101 waits for the Mac since 13:17'])
  assert.equal(await testsLook(w, told, hold), 'nap')
  assert.deepEqual(w.said.slice(1, 3), ['tests: goes on: no ticket waits', "tests v1.2.0: the full suite, the night's run, beside the builds"])
  assert.deepEqual([w.ran.length, w.done], [1, 'v1.2.0'])
})

test('a suite a ticket session stopped: no tested tag, no bug items, said, and the same release runs again after', async () => {
  const w = world({ runs: [{ yielded: [WAITS] }] })
  assert.equal(await testsLook(w), 'hold')
  assert.deepEqual([w.added, w.done, w.night, w.steps], [[], '', NIGHT, ['running v1.2.0', 'idle']])
  assert.equal(w.said.at(-1), 'tests v1.2.0: yielded: ABC-101 waits for the Mac; this release runs again after')
  assert.equal(await testsLook(w), 'nap')           // nobody waits now: the same tag, run again
  assert.deepEqual([w.ran.length, w.done], [2, 'v1.2.0'])
})

test('the job naps 10 s while it holds, and Stop ends it', async () => {
  const w = world({ macs: [[WAITS]], stopAfter: 2 })
  await testsJob(w)
  assert.deepEqual(w.naps, [POLL, POLL])
  assert.deepEqual(w.ran, [])
})

test('its code changed: the job starts again on the new files after the look, said once, with no nap', async () => {
  const w = world({ tested: 'v1.2.0', codes: ['c1', 'c1', 'c2'], stopAfter: 9 })
  await testsJob(w)
  assert.deepEqual([w.agains, w.naps], [1, [NAP]])
  assert.deepEqual(w.said, ['tests: its code changed: it starts again on the new files'])
})

test('a suite that runs when the code changes finishes first: its bugs queued, then the start again', async () => {
  const w = world({ runs: [FAILED, AGAIN], codes: ['c1', 'c2'], stopAfter: 9 })
  await testsJob(w)
  assert.deepEqual([w.done, w.added.length, w.agains, w.naps], ['v1.2.0', 1, 1, []])
  assert.equal(w.said.at(-1), 'tests: its code changed: it starts again on the new files')
})

test('while it holds for a ticket session, new files start it again too', async () => {
  const w = world({ macs: [[WAITS]], codes: ['c1', 'c2'], stopAfter: 9 })
  await testsJob(w)
  assert.deepEqual([w.agains, w.ran, w.naps], [1, [], []])
})

test('a passed or a failed run scans once; a yielded run, or a ticket session that waits, does not', async () => {
  for (const runs of [[], [FAILED, AGAIN]]) {
    const w = world({ runs })
    await testsLook(w)
    assert.equal(w.scans, 1)
  }
  const yielded = world({ runs: [{ yielded: [WAITS] }] })
  await testsLook(yielded)
  assert.equal(yielded.scans, 0)
  const waits = world()                             // a ticket session asks as the suite ends: the next release scans
  waits.run = () => (waits.macs = [[WAITS]], PASSED)
  await testsLook(waits)
  assert.deepEqual([waits.scans, waits.done], [0, 'v1.2.0'])    // tested and counted, only not scanned
})
