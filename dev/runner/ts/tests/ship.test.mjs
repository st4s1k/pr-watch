// A built item shipped (runner/ts/ship.ts) on a made-up world: the parse check and the docs check, then the push and
// the release; one fix session in the fix folder when either fails, its sha checked again; still failing, or a fix
// session that did not finish: parked (stopping when the park cannot); the usage limit: the check again once it
// resets, never parked; the check timed out twice on a file: stopping, with no fix session.
// The bash side: shipreal.test.mjs and test_shipdocs.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { cargoFailing, docsFailing, fixPrompt, notParsing, ship, testsFailing } from '../ship.ts'
import { POLL } from '../macwait.ts'
import { WAITS } from './mackit.mjs'
import { shipKit } from './shipkit.mjs'

const held = (line) => /holds|goes on/.test(line)   // the hold's lines among a ship's
const BUILT = 'built00aaa'
const FIXED = 'fixed00bbb'

function world(built = { 'a.py': 'x = 1\n' }, fixed = { 'a.py': 'x = 1\n' }) {
  const w = shipKit()
  w.files[BUILT] = built
  w.files[FIXED] = fixed
  return w
}

test('it parses: pushed and released under the ship lock, no session', async () => {
  const w = world()
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.steps, ['parse python a.py', 'hold', 'fetch', `push ${BUILT}`, `shipped ${BUILT}`, 'fetch',
    'cut v1.3.0 at main0', 'let go'])
})

test('it does not parse: one fix session in the fix folder, its sha checked again and shipped', async () => {
  const w = world({ 'a.py': 'BROKEN\n' })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.steps.slice(0, 5), ['parse python a.py', `fix tree ${BUILT}`, 'session fix', 'parse python a.py',
    'hold'])
  assert.ok(w.steps.includes(`push ${FIXED}`))
  assert.equal(w.tasks[0], fixPrompt(notParsing(BUILT, ['a.py'], '/t/sessions/syntax-built00.log'), '../pr-watch-work/fix',
    '../pr-watch-work/dev'))
})

test('the parse check timed out twice on a file: stopping, that file named, no fix session, no push', async () => {
  const w = world({ 'big.py': 'x = 1\n' })
  w.slow['big.py'] = 2
  assert.equal(await ship(w, BUILT), 'stopping')
  assert.deepEqual(w.steps, ['parse python big.py', 'parse python big.py'])
  assert.deepEqual(w.said, ['  the parse check timed out on big.py: checking it once more',
    '  the parse check timed out on big.py: stopping'])
})

test('still failing after the fix session: parked, its files named (3 at most); nothing pushed', async () => {
  const broken = { 'a.py': 'BROKEN', 'b.py': 'BROKEN', 'c.sh': 'BROKEN', 'd.sh': 'BROKEN' }
  const w = world({ 'a.py': 'BROKEN\n' }, broken)
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.ok(w.steps.includes(`park.py First item. What it does. · it still does not parse after a fix session (a.py ` +
    `b.py c.sh; log /t/sessions/syntax-fixed00.log) · fixed00`))
  assert.ok(!w.steps.some((s) => s.startsWith('push')))
})

test('still failing: parked by the title its build started with, when it has one', async () => {
  const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'BROKEN\n' })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT, 'Old title.'), 'parked')
  assert.ok(w.steps.some((s) => s.startsWith('park.py Old title. · it still does not parse')))
})

test('its item was parked during the build: no check, no push, its build kept for the unpark, said', async () => {
  const w = world()
  w.parkedSlug = (title) => (title === 'Old title.' ? 'old-title' : null)
  assert.equal(await ship(w, BUILT, 'Old title.'), 'parked')
  assert.deepEqual(w.steps, [`refs/parked/old-title ${BUILT}`])
  assert.ok(w.said.some((l) => l.includes('not pushed: its item was parked during the build')))
})

test('still failing and the park could not: stopping, said', async () => {
  const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'BROKEN\n' })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  w.parked = false
  assert.equal(await ship(w, BUILT), 'stopping')
  assert.equal(w.said.at(-1), '  still failing after a fix session: stopping')
})

test('a fix session that did not finish: parked with its result line, or that there was none', async () => {
  for (const [result, said] of [['FAILED fix · no idea', 'FAILED fix · no idea'], ['', 'no result line']]) {
    const w = world({ 'a.py': 'BROKEN\n' })
    w.sessions = [{ result }]
    assert.equal(await ship(w, BUILT), 'parked')
    assert.ok(w.steps.includes(`park.py First item. What it does. · the fix session did not finish (${said}); log ` +
      '/t/sessions/syntax-built00.log · built00'))
  }
})

test('the usage limit stopped the fix session: the check again once it resets, with a fix session of its own', async () => {
  const w = world({ 'a.py': 'BROKEN\n' })
  const limitWait = { seconds: 1500, again: 'again at 20:51 (the limit resets 20:50)' }
  w.sessions = [{ limited: true, limitWait }, { result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.slept, [1500])
  assert.equal(w.steps.filter((s) => s === 'session fix').length, 2)
  assert.ok(w.said.includes('  the usage limit stopped the fix session: the check again at 20:51 (the limit resets 20:50)'))
})

test('the push could not land: unpushed, so the stop line names the push', async () => {
  const w = world()
  w.moved = true
  w.rebases = [false, false]
  assert.equal(await ship(w, BUILT), 'unpushed')
})

test("the fix session's task names its folder, the build folder and its one last line", () => {
  const task = fixPrompt(notParsing('abc', ['a.py'], '/t/x.log'), '../pr-watch-work/bugfix', '../pr-watch-work/bugs')
  assert.match(task, /^Scripts of commit abc do not parse \(log: \/t\/x\.log\)\. /)
  assert.match(task, /The commit is checked out in \.\.\/pr-watch-work\/bugfix: fix the syntax there/)
  assert.match(task, /Do not touch \.\.\/pr-watch-work\/bugs: the next item is being built in it, /)
  assert.match(task, /End with exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>\.$/)
})

test('its README grew past test_docs: one fix session in the fix folder, its sha checked again and shipped', async () => {
  const w = world({ 'README.md': 'TOO LONG\n' }, { 'README.md': 'short\n' })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.steps.slice(0, 7), [`fix tree ${BUILT}`, `test_docs at ${BUILT}`, `fix tree ${BUILT}`, 'session fix',
    `fix tree ${FIXED}`, `test_docs at ${FIXED}`, 'hold'])
  assert.ok(w.steps.includes(`push ${FIXED}`))
  assert.equal(w.tasks[0], fixPrompt(docsFailing(BUILT, '/t/sessions/docs-built00.log'), '../pr-watch-work/fix', '../pr-watch-work/dev'))
  assert.deepEqual(w.said.slice(0, 4), ['  built00 parses (the tests job tests its release)', '  built00 fails test_docs',
    '  fixed00 parses (the tests job tests its release)', '  fixed00 passes test_docs'])
})

test('test_docs still fails after the fix session: parked with its log, nothing pushed', async () => {
  const w = world({ 'docs/x/README.md': 'TOO LONG\n' }, { 'docs/x/README.md': 'TOO LONG\n' })
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.ok(w.steps.includes('park.py First item. What it does. · test_docs still fails after a fix session (log ' +
    '/t/sessions/docs-fixed00.log) · fixed00'))
  assert.ok(!w.steps.some((s) => s.startsWith('push')))
})

test('scripts that do not parse are fixed first; test_docs failing then gets a fix session of its own', async () => {
  const w = world({ 'a.py': 'BROKEN\n', 'README.md': 'TOO LONG\n' }, { 'a.py': 'x = 1\n', 'README.md': 'TOO LONG\n' })
  w.files.again00ccc = { 'a.py': 'x = 1\n', 'README.md': 'short\n' }
  w.sessions = [{ result: `READY ${FIXED} fix` }, { result: 'READY again00ccc fix' }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.steps.slice(0, 10), ['parse python a.py', `fix tree ${BUILT}`, 'session fix', 'parse python a.py',
    `fix tree ${FIXED}`, `test_docs at ${FIXED}`, `fix tree ${FIXED}`, 'session fix', 'parse python a.py',
    'fix tree again00ccc'])
  assert.equal(w.tasks[1], fixPrompt(docsFailing(FIXED, '/t/sessions/docs-fixed00.log'), '../pr-watch-work/fix', '../pr-watch-work/dev'))
  assert.ok(w.steps.includes('push again00ccc'))
})

test('the fix folder could not be put at the commit for test_docs: stopping, no fix session, no push', async () => {
  const w = world({ 'README.md': 'x\n' })
  w.noTree = true
  assert.equal(await ship(w, BUILT), 'stopping')
  assert.deepEqual(w.steps, [`fix tree ${BUILT}`])
})

test("the docs fix session's task: test_docs's log, the README kept short, test_docs its only test", () => {
  const task = fixPrompt(docsFailing('abc', '/t/d.log'), '../pr-watch-work/fix', '../pr-watch-work/dev')
  assert.match(task, /^PR Watch's test_docs fails on commit abc \(log: \/t\/d\.log\)\. /)
  assert.match(task, /checked out in \.\.\/pr-watch-work\/fix: fix the README or the docs there \(the README stays short: /)
  assert.match(task, /run tests\/run\.sh test_docs there and no other test /)
})

test('a fix on a cheaper model that leaves the check failing, or does not finish: one more fix on Opus, high, then shipped', async () => {
  const FIXED2 = 'fixed00ccc'
  for (const first of [{ result: `READY ${FIXED} fix`, model: 'sonnet' }, { result: 'FAILED fix · red', model: 'sonnet' }]) {
    const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'BROKEN\n' })
    w.files[FIXED2] = { 'a.py': 'x = 1\n' }
    w.sessions = [first, { result: `READY ${FIXED2} fix` }]
    assert.equal(await ship(w, BUILT), 'shipped')
    assert.deepEqual(w.opts, [{ retry: false }, { retry: true }])
    assert.ok(w.steps.includes(`push ${FIXED2}`))
  }
})

test('the Opus fix that leaves it failing too, or a fix that ran on Opus: parked, no third fix', async () => {
  const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'BROKEN\n' })
  w.files.fixed00ccc = { 'a.py': 'BROKEN\n' }
  w.sessions = [{ result: `READY ${FIXED} fix`, model: 'sonnet' }, { result: 'READY fixed00ccc fix' }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.equal(w.opts.length, 2)
  const opus = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'BROKEN\n' })
  opus.sessions = [{ result: `READY ${FIXED} fix` }]               // the fix ran on Opus already
  assert.equal(await ship(opus, BUILT), 'parked')
  assert.equal(opus.opts.length, 1)
})

test('a fix cut off by the network gets no Opus retry (as the usage limit does not); it parks as before', async () => {
  const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'x = 1\n' })
  w.sessions = [{ offline: true, model: 'sonnet' }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.deepEqual(w.opts, [{ retry: false }])
})

test('a fix ending on the API credit: no Opus retry, no park; the check goes on after a wait', async () => {
  const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'x = 1\n' })
  w.sessions = [{ credit: true, model: 'sonnet' }, { result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.opts, [{ retry: false }, { retry: false }])
})

test('a fix ending on the login: no Opus retry, no park; the check goes on at once (the login wait holds its start)', async () => {
  const w = world({ 'a.py': 'BROKEN\n' }, { 'a.py': 'x = 1\n' })
  w.sessions = [{ login: true, model: 'sonnet' }, { result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.opts, [{ retry: false }, { retry: false }])
  assert.ok(w.said.includes('  the fix session was cut off (the login): the check again once it works'))
  assert.deepEqual(w.slept, [])
})

test('a ticket session waits for the Mac: no check starts until it ends, a fix\'s re-check too', async () => {
  const w = world()
  w.macs = [[WAITS], [WAITS], []]
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.slept, [POLL, POLL])
  assert.deepEqual(w.said.filter(held), ['  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits'])
  assert.equal(w.steps[0], 'parse python a.py')
  const fix = world({ 'a.py': 'BROKEN\n' })
  fix.sessions = [{ result: `READY ${FIXED} fix` }]
  fix.macs = [[], [WAITS], []]                         // the first check goes, the fix's re-check waits
  assert.equal(await ship(fix, BUILT), 'shipped')
  assert.deepEqual(fix.slept, [POLL])
  assert.deepEqual(fix.steps.slice(0, 4), ['parse python a.py', `fix tree ${BUILT}`, 'session fix', 'parse python a.py'])
  assert.deepEqual(fix.said.filter(held), ['  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits'])
})

test('no ticket session waits: the ship goes on at once, nothing said, nothing slept', async () => {
  const w = world()
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual([w.said.filter(held), w.slept], [[], []])
})

test("its changed files' tests fail (leaving out page tests): one fix session in the fix folder, its sha checked again and shipped", async () => {
  const w = world({ 'bin/x/api.py': 'x = 1\n' }, { 'bin/x/api.py': 'x = 2\n' })
  w.tests = { [BUILT]: ['x.tests.test_api', 'test_components', 'test_pages'], [FIXED]: ['x.tests.test_api', 'test_components'] }
  w.failingTests = ['x.tests.test_api']
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  const orig = w.itemTests
  w.itemTests = (tests, log) => {
    if (w.at['/w/pr-watch-work/fix'] === FIXED) w.failingTests = []
    return orig(tests, log)
  }
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.deepEqual(w.steps.slice(0, 8), ['parse python bin/x/api.py', `fix tree ${BUILT}`,
    'item tests x.tests.test_api · /t/sessions/tests-built00.log', `fix tree ${BUILT}`, 'session fix',
    'parse python bin/x/api.py', `fix tree ${FIXED}`, 'item tests x.tests.test_api · /t/sessions/tests-fixed00.log'])
  assert.equal(w.tasks[0], fixPrompt(testsFailing(BUILT, ['x.tests.test_api'], '/t/sessions/tests-built00.log'),
    '../pr-watch-work/fix', '../pr-watch-work/dev'))
  const said = w.said.indexOf("  built00 runs its changed files' tests: x.tests.test_api")
  assert.ok(said >= 0 && said < w.said.indexOf("  built00 fails its changed files' tests: x.tests.test_api"))   // before they run
  assert.ok(w.said.includes("  built00 fails its changed files' tests: x.tests.test_api"))
  assert.ok(w.said.includes("  fixed00 passes its changed files' tests (x.tests.test_api)"))
  assert.ok(w.steps.includes(`push ${FIXED}`))
})

test("a changed file's test that fails on origin/main too does not block the push; one that passes there still does", async () => {
  const w = world({ 'bin/x/api.py': 'x = 1\n' })
  w.tests = { [BUILT]: ['test_layers', 'x.tests.test_api'] }
  w.failingTests = ['test_layers']
  w.failOnMain = (tests) => {
    w.steps.push(`on main ${tests.join(' ')}`)
    return tests.filter((t) => t === 'test_layers')
  }
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.ok(w.steps.includes('on main test_layers'))
  assert.ok(w.said.includes('  built00 fails on main too, not held against it: test_layers'))
  assert.ok(w.steps.includes(`push ${BUILT}`))
})

test("a test that fails on main too holds the item when its log has a failure line main's lacks; the same lines do not", async () => {
  const mk = (item) => {
    const w = world({ 'bin/x/api.py': 'x = 1\n' })
    w.tests = { [BUILT]: ['test_architecture'] }
    w.failingTests = ['test_architecture']
    w.failOnMain = (tests) => tests
    w.lines['/t/sessions/tests-built00.log'] = item
    w.lines['/t/sessions/tests-built00-main.log'] = ['a.rs:1: API-1']
    return w
  }
  const same = mk(['a.rs:1: API-1'])
  await ship(same, BUILT)
  assert.ok(same.said.includes('  built00 fails on main too, not held against it: test_architecture'))
  const more = mk(['a.rs:1: API-1', 'b.rs:151: API-5121'])
  await ship(more, BUILT)
  assert.ok(more.said.includes('  built00 fails on main too, and adds: b.rs:151: API-5121'))
  assert.ok(more.said.some((l) => l.startsWith("  built00 fails its changed files' tests: test_architecture")))
})

test('an empty test list runs nothing and never says it fails on main too', async () => {
  const w = world({ 'bin/x/api.py': 'x = 1\n' })
  w.tests = { [BUILT]: [''] }
  w.failOnMain = () => ['']
  await ship(w, BUILT)
  assert.ok(!w.said.some((l) => l.includes('fails on main too') || l.includes('runs its changed files')))
})

test('browser tests the page-test list does not name (test_switchhelp, test_native) are left out of the before-push run', async () => {
  const w = world({ 'bin/x/api.py': 'x = 1\n' })
  w.tests = { [BUILT]: ['test_switchhelp.Words', 'test_native.Painted', 'x.tests.test_api'] }
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.ok(w.steps.includes('item tests x.tests.test_api · /t/sessions/tests-built00.log'))
})

test('a change that maps to more than 12 test modules (bin/core) runs none before the push: the tests job has them', async () => {
  const w = world({ 'bin/x/api.py': 'x = 1\n' })
  w.tests = { [BUILT]: Array.from({ length: 231 }, (_, i) => `x.tests.test_m${i}`) }
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.ok(!w.steps.some((s) => s.startsWith('item tests')))
  assert.ok(w.said.some((l) => l.includes('231 test modules') && l.includes('left to the tests job')))
})

test("its changed files' tests still fail after the fix session: parked with its tests and log, nothing pushed", async () => {
  const w = world({ 'bin/x/api.py': 'x = 1\n' }, { 'bin/x/api.py': 'x = 1\n' })
  w.tests = { [BUILT]: ['x.tests.test_api'], [FIXED]: ['x.tests.test_api'] }
  w.failingTests = ['x.tests.test_api']
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.ok(w.steps.includes("park.py First item. What it does. · its changed files' tests still fail after a fix session " +
    '(x.tests.test_api; log /t/sessions/tests-fixed00.log) · fixed00'))
  assert.ok(!w.steps.some((s) => s.startsWith('push')))
})

test('when a build ships, queueDone marks its item (or each shipped commit of a tests batch) done in dev/queue/done/<lane>/', async () => {
  const w = world({ 'bin/a.py': 'x = 1\n' })
  const done = []
  w.queueDone = (title, sha) => done.push([title, sha])
  assert.equal(await ship(w, BUILT, 'First item.'), 'shipped')
  assert.deepEqual(done, [['First item.', BUILT]])
})



test('Bugs queued at the push: nothing pushed or released, one line, the item neither shipped nor parked', async () => {
  const w = world()
  w.bugs = 2
  assert.equal(await ship(w, BUILT), 'held')
  assert.deepEqual(w.said.filter((l) => /bugs queued/.test(l)), [`  ${BUILT.slice(0, 7)} not pushed: 2 bugs queued`])
  assert.ok(!w.steps.some((s) => /^(push|shipped|cut|park)/.test(s)))
})

test('no Bugs queued at the push: pushed and released as before', async () => {
  const w = world()
  w.bugs = 0
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.ok(w.steps.includes(`push ${BUILT}`))
})

// the item's file in the queue as the ship began, and after the build's checks
const itemWorld = (later) => {
  const w = world()
  let calls = 0
  w.itemText = () => (calls++ === 0 ? 'Item text.' : later)
  return w
}
for (const [what, later] of [['edited (a Next line added)', 'Item text.\nNext: finish it.'], ['parked or removed', null]]) {
  test(`its item was ${what} after the build began: nothing pushed, one line, held`, async () => {
    const w = itemWorld(later)
    assert.equal(await ship(w, BUILT, 'First item.'), 'held')
    assert.deepEqual(w.said.filter((l) => /not pushed/.test(l)), [`  ${BUILT.slice(0, 7)} not pushed: its item changed since the build began`])
    assert.ok(!w.steps.some((s) => /^(push|shipped|cut|park)/.test(s)))
  })
}

test('its item is unchanged: pushed as before', async () => {
  const w = itemWorld('Item text.')
  assert.equal(await ship(w, BUILT, 'First item.'), 'shipped')
  assert.ok(w.steps.includes(`push ${BUILT}`))
})

test('a rust commit whose cargo test fails twice is parked, never pushed', async () => {
  const w = world({ 'crates/prw/src/main.rs': 'fn main() {}\n' }, { 'crates/prw/src/main.rs': 'fn main() {}\n' })
  w.cargoFailing = ['test']
  w.sessions = [{ result: `READY ${FIXED} fix` }]
  assert.equal(await ship(w, BUILT), 'parked')
  assert.deepEqual(w.steps.filter((s) => s.startsWith('session')), ['session fix'])
  assert.ok(w.steps.includes('park.py First item. What it does. · its cargo check still fails after a fix session ' +
    '(test; log /t/sessions/cargo-fixed00.log) · fixed00'))
  assert.ok(!w.steps.some((s) => s.startsWith('push')))
  assert.match(cargoFailing(FIXED, ['test'], 'L').todo, /cargo test/)
})

test('a rust commit that passes cargo ships as any other', async () => {
  const w = world({ 'crates/prw/src/main.rs': 'fn main() {}\n' })
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.ok(w.steps.some((s) => s.startsWith('cargo ')))
})

// The three systems run once a day on main's head (systemsday.ts), never before a ship (the maintainer, 2026-10-29:
// "yes to all five and the split"): a rust commit ships on this Mac's cargo alone, whatever the systems would say
test('a rust commit ships on cargo alone: the three systems are not asked', async () => {
  const w = world({ 'crates/prw/src/main.rs': 'fn main() {}\n' })
  w.systems = () => {
    throw new Error('the ship asked the three systems')
  }
  assert.equal(await ship(w, BUILT), 'shipped')
  assert.ok(w.steps.some((s) => s.startsWith('cargo ')))
  assert.ok(w.steps.includes(`push ${BUILT}`))
})

// The 2026-11-02 ship that waited 4.5 h for a fix session of an item another ship had put on main
const cargoWorld = () => {
  const w = world({ 'crates/prw/src/main.rs': 'fn main() {}\n' })
  w.cargoFailing = ['test']
  return w
}

test('a ship started for an item done with its sha runs no check and no push, and answers shipped', async () => {
  const w = cargoWorld()
  w.itemDone = (title, sha) => title === 'First item.' && sha === BUILT
  assert.equal(await ship(w, BUILT, 'First item.'), 'shipped')
  assert.deepEqual(w.steps, [])
  assert.deepEqual(w.said, [`  ${BUILT.slice(0, 7)} not checked: its item is done with this commit`])
})

test('a done item of the same title but another commit still ships', async () => {
  const w = world()
  w.itemDone = (title, sha) => title === 'First item.' && sha === 'other'
  assert.equal(await ship(w, BUILT, 'First item.'), 'shipped')
  assert.ok(w.steps.includes(`push ${BUILT}`))
})

for (const [what, text, answer] of [['shipped meanwhile', 'done', 'shipped'], ['parked meanwhile', 'parked', 'held']]) {
  test(`a fix session's wait ends when its item was ${what}: no session, no push, ${answer}`, async () => {
    const w = cargoWorld()
    w.itemText = () => (text === 'done' ? 'Item text.' : null)
    let seen = 'Item text.'
    w.itemText = () => seen
    w.session = async (task, label, opts) => {
      w.steps.push(`session ${label}`)
      if (text === 'done') w.itemDone = () => true
      else seen = null
      return opts.over() ? { result: '', answer: '', limited: false, offline: false, login: false, credit: false, model: '', stopped: true } : {}
    }
    assert.equal(await ship(w, BUILT, 'First item.'), answer)
    assert.ok(!w.steps.some((s) => /^(push|shipped|cut|park)/.test(s)))
  })
}
