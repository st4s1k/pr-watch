// A tools item from built to landed or parked (runner/ts/toolsland.ts) on a made-up world: the check passed, the item
// pushed to main under the land lock and the ship lock (no work.md line), the clone taking main; runner
// files restart the runners and the item is live once they did, at once when none restarts; a clone that cannot take
// main yet; one fix session for a failed check; parked after it (pushed too), on a clash, on a session that asks; a
// main that moved before the push, with no new check when it gained only words; a clash in the board's version line
// alone settled; a push that waits for GitHub. The bash side:
// toolsreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { CUT_WAIT, failedChecks, fixPrompt, land, notesOnly, settleLive } from '../toolsland.ts'
import { PLUGIN } from '../versionclash.ts'
import { T, toolsKit, WT } from './toolskit.mjs'

const ITEM = 'First item.'
const BRANCH = 'tools/first-item'
const LOG = `${T}/sessions/tools-check-first-item.log`
const landed = (w) => w.steps.includes('push') && w.steps.includes(`drop tree ${BRANCH}`)
const board = (version, about = 'The board.') =>   // the board's plugin.json
  `{\n  "name": "devboard",\n  "version": "${version}",\n  "description": "${about}"\n}\n`

test('it passes: pushed under the land lock and the ship lock with no work.md line, the clone takes main', async () => {
  const w = toolsKit()
  await land(w, ITEM, BRANCH)
  assert.deepEqual(w.steps, [`checkout ${BRANCH}`, 'check', 'hold', 'hold ship', 'push', 'let go ship',
    `queue done ${ITEM} wthead0`, `drop tree ${BRANCH}`, 'take main', 'let go'])
  assert.ok(!w.steps.some((s) => s.startsWith('tools-work') || s.startsWith('commit work.md')))
  assert.deepEqual(w.flights, ["check --note the runner's own check", 'merge --note onto main, pushed',
    'done --note the board reloads by itself'])
  assert.deepEqual(w.said, ['  check passed (ALL BOARD CHECKS PASSED (fake))', '  pushed wthead0 to main'])
})

test("runner files: the runners restart after their items; the item is live once none waits to restart", async () => {
  const w = toolsKit()
  w.changed = ['runner/x.sh', 'devboard/y.ts']
  w.restartSaid = 'restarts after its item: pr-watch-queue · stays stopped: pr-watch-bugs'
  w.restartMarks = true                             // the feature runner marked
  await land(w, ITEM, BRANCH)
  assert.ok(w.steps.includes('restart'))
  assert.equal(w.flights.at(-1), "live --note waits for the runners' restart, each after its item; the board reloads by itself")
  assert.ok(w.said.includes('  restart on the new files (restarts after its item: pr-watch-queue · stays stopped: pr-watch-bugs)'))
  settleLive(w)
  assert.equal(w.flights.length, 3)
  w.restartMarks = false
  settleLive(w)
  assert.equal(w.flights.at(-1), 'done --if live --note the runners restarted on it')
})

test('runner files, every runner that runs stopped by you: none restarts, so the item is done at once', async () => {
  const w = toolsKit()
  w.changed = ['runner/x.sh']
  w.restartSaid = 'stays stopped: pr-watch-bugs pr-watch-tools-runner'
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes('  restart on the new files (stays stopped: pr-watch-bugs pr-watch-tools-runner)'))
  assert.equal(w.flights.at(-1), 'done --note no runner to restart: each starts on the new files')
})

test('a clone that cannot take main yet: the item stays Live, why said; it goes live at a later pass', async () => {
  const w = toolsKit()
  w.takes = [{ waits: 'your edits to dev/devboard/x.ts in the clone', moved: [] }]
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes('  the clone takes it later: your edits to dev/devboard/x.ts in the clone'))
  assert.equal(w.flights.at(-1), 'live --note waits: your edits to dev/devboard/x.ts in the clone')
  assert.ok(w.steps.includes('let go'))              // the land lock goes: the item is on main
  settleLive(w)
  assert.equal(w.flights.at(-1), 'done --if live --note the board reloads by itself')
})

test('tools files from elsewhere (another Mac) come in at a pass: runner files among them restart the runners', () => {
  const w = toolsKit()
  w.takes = [{ waits: '', moved: ['runner/ts/x.ts'] }]
  w.restartSaid = 'restarts after its item: pr-watch-queue'
  settleLive(w)
  assert.ok(w.steps.includes('restart'))
  assert.equal(w.flights.at(-1), 'done --if live --note no runner to restart: each starts on the new files')
  const quiet = toolsKit()
  settleLive(quiet)
  assert.deepEqual([quiet.steps, quiet.flights], [['take main'], ['done --if live --note the runners restarted on it']])
})

test('a failed check gets one fix session in the worktree, told why; passing then: landed', async () => {
  const w = toolsKit()
  w.checks = [false, true]
  w.sessions = [{ result: 'READY abc fix' }]
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes('  check failed: (tests types)'))
  assert.deepEqual(w.tasks, [fixPrompt(T, WT, ITEM, BRANCH, 'devboard/check.sh failed (tests types)', LOG)])
  assert.ok(w.flights.includes('check --note a fix session: devboard/check.sh failed (tests types) --failed tests, type check'))
  assert.ok(landed(w))
})

test('still failing after its fix session: parked in the queue folder with why and its log, its branch kept; nothing landed', async () => {
  const w = toolsKit()
  w.itemFile = '/t/queue/tools/first-item.item'
  w.checks = [false, false]
  w.sessions = [{ result: 'READY abc fix' }]
  await land(w, ITEM, BRANCH)
  const why = `devboard/check.sh failed (tests types) after a fix session (log: ${LOG})`
  assert.deepEqual(w.steps.slice(-4), ['keep left', 'drop tree', `queue parked ${ITEM} · ${why}; its branch: ${BRANCH}`, 'drop tree'])
  assert.ok(w.said.includes(`  parked "${ITEM}": ${why} (its branch: ${BRANCH})`))
  assert.equal(w.flights.at(-1), 'clear')
  assert.ok(!w.steps.includes('hold') && !w.steps.includes('take main'))
})

test('a clash with main parks it at once, no fix session; main moved with no clash: rebased, said', async () => {
  const w = toolsKit()
  w.itemFile = '/t/queue/tools/first-item.item'
  w.onMainNow = false
  w.clash = ['a.ts', 'b.ts']
  await land(w, ITEM, BRANCH)
  assert.ok(w.steps.includes(`queue parked ${ITEM} · it clashes with main (a.ts b.ts): rebase it by hand; its branch: ${BRANCH}`))
  assert.ok(w.steps.includes('give up'))
  assert.deepEqual(w.tasks, [])
  const moved = toolsKit()
  moved.onMainNow = false
  await land(moved, ITEM, BRANCH)
  assert.equal(moved.said[0], '  rebased on main: wthead0')
})

test("only the board's version clashes: main's bumped as the item bumped its own, checked, landed", async () => {
  const w = toolsKit()
  w.onMainNow = false
  w.clash = [PLUGIN]
  w.stagesNow = [board('1.40.1'), board('1.42.0'), board('1.41.0')]
  await land(w, ITEM, BRANCH)
  assert.equal(w.settled, board('1.43.0'))
  assert.ok(landed(w))
  assert.deepEqual(w.said.slice(0, 2), ["  only the board's version clashed with main: 1.42.0 bumped to 1.43.0, as the " +
    'item bumped its own', '  rebased on main: wthead0'])
  assert.ok(w.steps.indexOf(`settle ${PLUGIN}`) < w.steps.indexOf('check'))
})

test('the description clashes too: parked as now, the rebase given up', async () => {
  const w = toolsKit()
  w.itemFile = '/t/queue/tools/first-item.item'
  w.onMainNow = false
  w.clash = [PLUGIN]
  w.stagesNow = [board('1.40.1'), board('1.42.0', 'Main.'), board('1.41.0', 'Item.')]
  await land(w, ITEM, BRANCH)
  assert.ok(w.steps.includes(`queue parked ${ITEM} · it clashes with main (${PLUGIN}): rebase it by hand; its branch: ${BRANCH}`))
  assert.ok(w.steps.includes('give up'))
  assert.ok(!w.steps.includes(`settle ${PLUGIN}`))
})

test('what the fix session is told: files left uncommitted, or nothing committed', async () => {
  const w = toolsKit()
  w.dirtyFiles = ['a', 'b', 'c', 'd', 'e', 'f']
  w.sessions = [{ result: 'PARKED cannot' }]
  await land(w, ITEM, BRANCH)
  assert.match(w.tasks[0], /check failed there: uncommitted changes in the worktree: a b c d e \(its output/)
  const none = toolsKit()
  none.itemFile = '/t/queue/tools/first-item.item'
  none.aheadCount = 0
  none.sessions = [{ result: 'FAILED fix · no idea' }]
  await land(none, ITEM, BRANCH)
  assert.match(none.tasks[0], /check failed there: nothing was committed on tools\/first-item \(/)
  assert.ok(none.steps.includes(`delete ${BRANCH}`))  // nothing on it to look at
  assert.equal(none.said.at(-1), `  parked "${ITEM}": the fix session says: fix · no idea`)
})

test('a page test in the commit goes to the fix session as the check failure', async () => {
  const w = toolsKit()
  w.pageTestFiles = ['crates/prw/tests/testsuite/x.rs']
  w.sessions = [{ result: 'PARKED cannot' }]
  await land(w, ITEM, BRANCH)
  assert.match(w.tasks[0], /check failed there: a page test in a bug or tools commit: crates\/prw\/tests\/testsuite\/x\.rs/)
  assert.deepEqual(w.checks, [])
})

test('a fix session that did not finish parks; one cut off: the check again in 30 min, or once the limit resets', async () => {
  const w = toolsKit()
  w.itemFile = '/t/queue/tools/first-item.item'
  w.checks = [false]
  await land(w, ITEM, BRANCH)
  assert.match(w.said.at(-1), /: the fix session did not finish \(no result line\) \(its branch/)
  const cut = toolsKit()
  cut.checks = [false, false]
  cut.sessions = [{ offline: true }, { result: 'READY abc fix' }]
  await land(cut, ITEM, BRANCH)
  assert.ok(cut.said.includes('  the fix session was cut off (the network): the check again in 30 min'))
  assert.equal(cut.slept, CUT_WAIT)
  assert.ok(landed(cut))   // the second session's fix passed
  const limited = toolsKit()
  limited.checks = [false, false]
  const limitWait = { seconds: 1500, again: 'again at 20:51 (the limit resets 20:50)' }
  limited.sessions = [{ limited: true, limitWait }, { result: 'READY abc fix' }]
  await land(limited, ITEM, BRANCH)
  assert.ok(limited.said.includes('  the usage limit stopped the fix session: the check again at 20:51 (the limit resets 20:50)'))
  assert.equal(limited.slept, 1500)
  assert.ok(landed(limited))
})

test('a fix session ending on the login: no Opus retry, no park; the check again once it works', async () => {
  const w = toolsKit()
  w.checks = [false, false]
  w.sessions = [{ login: true }, { result: 'READY abc fix' }]
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes('  the fix session was cut off (the login): the check again once it works'))
  assert.equal(w.slept, 0)   // no wait
  assert.ok(landed(w))
})

test('a fix session ending on the API credit: no Opus retry, no park; the check again in 30 min', async () => {
  const w = toolsKit()
  w.checks = [false, false]
  w.sessions = [{ credit: true, model: 'sonnet' }, { result: 'READY abc fix' }]
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes('  the API credit ran out in the fix session: the check again in 30 min'))
  assert.equal(w.slept, CUT_WAIT)
  assert.equal(w.sessions.length, 0)
  assert.ok(landed(w))
})

test('main moved before the push: checked again, then landed', async () => {
  const w = toolsKit()
  w.mains = [true, false, false]                     // the check's look, then the push's: main moved; the next look too
  await land(w, ITEM, BRANCH)
  assert.equal(w.steps.filter((s) => s === 'check').length, 2)
  assert.equal(w.steps.filter((s) => s === 'push').length, 1)
  assert.ok(w.steps.indexOf('rebase') > w.steps.indexOf('check'))        // rebased between the two checks
  assert.ok(landed(w))
})

test("main gained only words or pr-watch's own files since the check passed: landed with no new check, said", async () => {
  const w = toolsKit()
  w.mains = [true, false]
  w.since = ['work.md', 'specs/x.md', 'notes/y.md', 'mockups/z.html', 'memory/a.md', 'runner/charter.md']
  await land(w, ITEM, BRANCH)
  assert.equal(w.steps.filter((s) => s === 'check').length, 1)
  assert.ok(landed(w))
  assert.ok(w.said.includes("  no new check: since it passed, main gained only words or pr-watch's own files"))
})

test('a push GitHub does not take waits for it: 1, 2 min, said once, then pushed', async () => {
  const w = toolsKit()
  w.pushes = [false, false, true]
  await land(w, ITEM, BRANCH)
  assert.equal(w.said.filter((l) => l.startsWith('  push failed')).length, 1)
  assert.equal(w.slept, 60 + 120)
  assert.ok(landed(w))
})

test('the first check and a check after a fix session always run, words only or not', async () => {
  const first = toolsKit()
  first.onMainNow = false
  first.since = ['work.md']
  await land(first, ITEM, BRANCH)
  assert.equal(first.steps.filter((s) => s === 'check').length, 1)
  const fixed = toolsKit()                          // passed; main gained code: failed; fixed: checked, words or not
  fixed.checks = [true, false, true]
  fixed.mains = [true, false]
  fixed.sessions = [{ result: 'READY abc fix' }]
  const since = [['runner/x.ts'], []]
  fixed.changedSince = () => since.shift() ?? []
  await land(fixed, ITEM, BRANCH)
  assert.equal(fixed.steps.filter((s) => s === 'check').length, 3)
  assert.equal(fixed.tasks.length, 1)
})

test('git failed to say what changed since the check passed: checked again', async () => {
  const w = toolsKit()
  w.mains = [true, false]
  w.since = null
  await land(w, ITEM, BRANCH)
  assert.equal(w.steps.filter((s) => s === 'check').length, 2)
})

test('words only: work.md, specs/, notes/, mockups/, memory/ and runner/charter.md; anything else is code', () => {
  assert.ok(notesOnly(['work.md', 'specs/a.md', 'notes/b.md', 'mockups/c.png', 'memory/d.md', 'runner/charter.md']))
  assert.ok(notesOnly([]))
  for (const f of ['runner/x.ts', 'devboard/work.md', 'work.md.bak', 'runner/charter.mdx', 'specsheet.md', 'README.md']) {
    assert.ok(!notesOnly(['work.md', f]), f)
  }
})

test("the runner's own TypeScript in the board (its reader, the state files) restarts the runners; the rest of the board does not", async () => {
  for (const [file, restarts] of [['devboard/hooks/reader/queue.ts', true], ['devboard/hooks/statefiles.ts', true],
    ['devboard/hooks/dayview.ts', false]]) {
    const w = toolsKit()
    w.changed = [file]
    await land(w, ITEM, BRANCH)
    assert.equal(w.steps.includes('restart'), restarts, file)
  }
})

test('a fix on a cheaper model that leaves the check failing, or does not finish: one more fix on Opus, high, then landed', async () => {
  for (const first of [{ result: 'READY abc fix', model: 'sonnet' }, { result: 'PARKED not sure', model: 'sonnet' },
    { result: '', model: 'sonnet' }]) {
    const w = toolsKit()
    w.checks = [false, ...(first.result.startsWith('READY') ? [false] : []), true]
    w.sessions = [first, { result: 'READY abd fix' }]
    await land(w, ITEM, BRANCH)
    assert.deepEqual(w.opts, [{ retry: false }, { retry: true }], first.result)
    assert.ok(w.steps.includes('push'), first.result)
    assert.ok(w.flights.some((f) => f.includes('one more fix session, on Opus')), first.result)
    assert.equal(w.steps.filter((s) => s === 'clean tree').length, 1, first.result)    // the Opus fix starts from the commit
  }
})

test('the Opus fix that leaves it failing too, or a fix that ran on Opus: parked, no third fix', async () => {
  const w = toolsKit()
  w.checks = [false, false, false]
  w.sessions = [{ result: 'READY abc fix', model: 'sonnet' }, { result: 'READY abd fix' }]
  await land(w, ITEM, BRANCH)
  assert.equal(w.opts.length, 2)
  const opus = toolsKit()
  opus.checks = [false, false]
  opus.sessions = [{ result: 'READY abc fix' }]
  await land(opus, ITEM, BRANCH)
  assert.equal(opus.opts.length, 1)
})

test('the clone waits: the wait is written with its why and how far behind, told to pr-watch-dev once, removed once it has main', () => {
  const w = toolsKit()
  w.takes = [{ waits: 'the clone is not on main', moved: [], behind: 7 }, { waits: 'the clone is not on main', moved: [], behind: 8 },
    { waits: 'your edits to dev/README.md in the clone', moved: [], behind: 9 }, { waits: '', moved: [] }]
  settleLive(w)
  assert.deepEqual(w.cloneRow, { why: 'the clone is not on main', behind: 7, told: true })
  assert.deepEqual(w.told, ['Clone waits: the clone is not on main · 7 behind · since 14:23'])
  settleLive(w)                                     // the same why: nothing more told
  assert.equal(w.told.length, 1)
  settleLive(w)                                     // a new why: told
  assert.equal(w.told.at(-1), 'Clone waits: your edits to dev/README.md in the clone · 9 behind · since 14:23')
  settleLive(w)
  assert.equal(w.cloneRow, null)
})

test('a tell that did not go is tried again at the next pass', () => {
  const w = toolsKit()
  w.tellWorks = false
  w.takes = [{ waits: 'x', moved: [], behind: 1 }, { waits: 'x', moved: [], behind: 1 }]
  settleLive(w)
  settleLive(w)
  assert.equal(w.told.length, 2)
})

test('the queue folder: a landed item\'s file goes to done; a part built (a new text in its part file) replaces the file', async () => {
  const done = toolsKit()
  await land(done, ITEM, BRANCH)
  assert.ok(done.steps.includes(`queue done ${ITEM} wthead0`))
  const part = toolsKit()
  part.part = `**${ITEM}** *(S · bug)* Part 1 built.`
  await land(part, ITEM, BRANCH)
  assert.ok(part.steps.includes(`queue part ${ITEM} /t/state/items/tools-x.item wthead0`))   // with the commit's sha
  assert.ok(!part.steps.some((s) => s.startsWith('queue done')))
  assert.equal(part.part, '')                       // the part file is gone once used
})

test('a queue folder that does not take the change is said, the landing goes on', async () => {
  const w = toolsKit()
  w.queueSaves = false
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes(`  the queue folder did not take "${ITEM}" (see queue.log): it stays queued`))
  assert.ok(w.steps.includes('take main'))
})

test('a park of a folder item parks it in the queue folder with its why; nothing pushed, no work.md line', async () => {
  const w = toolsKit()
  w.itemFile = '/t/queue/tools/first-item.item'
  w.checks = [false]
  w.sessions = [{ result: 'PARKED not now' }]
  await land(w, ITEM, BRANCH)
  assert.deepEqual(w.steps.filter((s) => s.startsWith('queue parked')),
    [`queue parked ${ITEM} · the fix session says: not now; its branch: ${BRANCH}`])
  assert.ok(!w.steps.some((s) => s.startsWith('tools-work') || s === 'push' || s.startsWith('commit')))
  assert.equal(w.steps.at(-1), 'drop tree')
})

test('a queue folder that does not take the park is said', async () => {
  const w = toolsKit()
  w.itemFile = '/t/queue/tools/first-item.item'
  w.queueSaves = false
  w.checks = [false]
  w.sessions = [{ result: 'PARKED not now' }]
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes(`  the queue folder did not park "${ITEM}" (see queue.log): it stays queued`))
})

test('a park with no file in the queue folder: said, nothing pushed, no commit', async () => {
  const w = toolsKit()
  w.checks = [false]
  w.sessions = [{ result: 'PARKED not now' }]
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes(`  park: no item "${ITEM}" in the queue folder`))
  assert.ok(!w.steps.some((s) => s.startsWith('queue parked') || s === 'push' || s.startsWith('commit') || s.startsWith('tools-work')))
})

test('failedChecks names the failed parts of both runs', () => {
  assert.equal(failedChecks('x\nFAILED: tests types\ny\nFAILED: window\n'), 'tests types window')
})

test('the fix prompt asks only for the failing parts', () => {
  const p = fixPrompt(T, WT, ITEM, BRANCH, 'why', LOG)
  assert.ok(p.includes('only the parts that failed') && !p.includes('check.sh --no-update until it passes'))
})

test('a part-built item whose build wrote no part text stays queued: done is never called; a one-part item is closed', async () => {
  const stay = toolsKit()
  stay.text = '**X** *(S · bug)* Built in 3 parts.\nPart 1 built 2026-11-03: a.\nPart 2, second slice built: b.\n'
  await land(stay, ITEM, BRANCH)
  assert.ok(!stay.steps.some((s) => s.startsWith('queue ')))
  const last = toolsKit()
  last.text = '**X** *(S · bug)* Built in 2 parts.\nPart 1 built: a.\nPart 2, last slice built: b.\n'
  await land(last, ITEM, BRANCH)
  assert.ok(last.steps.includes(`queue done ${ITEM} wthead0`))
})
