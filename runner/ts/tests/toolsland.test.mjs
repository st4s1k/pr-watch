// A tools item from built to merged or parked (runner/ts/toolsland.ts) on a made-up world: the check passed, merged under
// the land lock, the item under Done with its first commit's words; runner files restart the runners and the item is
// live once they did, at once when none restarts; one fix session for a failed check; parked after it, on a clash, on a session that asks; a main
// that moved, with no new check when it gained only words; a merge that waits for the live folder; a work.md being
// edited. The bash side:
// devboard/tests/test_toolsrunner.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { CUT_WAIT, EDIT_LOOK, fixPrompt, inTheWay, land, MERGE_LOOK, notesOnly, settleLive, summaryOf } from '../toolsland.ts'
import { T, toolsKit, WT } from './toolskit.mjs'

const ITEM = 'First item.'
const BRANCH = 'tools/first-item'
const LOG = '/t/sessions/tools-check-first-item.log'

test('it passes: merged under the land lock, the item under Done with its first commit\'s words, the worktree gone', async () => {
  const w = toolsKit()
  await land(w, ITEM, BRANCH)
  assert.deepEqual(w.steps, [`checkout ${BRANCH}`, 'check', 'hold', `merge ${BRANCH}`,
    `tools-work done · ${ITEM} · merged0 · What it did, in *plain* words.`, `commit work.md: ${ITEM} done (merged0)`,
    `drop tree ${BRANCH}`, 'let go'])
  assert.deepEqual(w.flights, ["check --note the runner's own check", 'merge --note into the live folder',
    'done --note the board reloads by itself'])
  assert.deepEqual(w.said, ['  check passed (ALL BOARD CHECKS PASSED (fake))', "  merged merged0 into the tools' main"])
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

test('a failed check gets one fix session in the worktree, told why; passing then: merged', async () => {
  const w = toolsKit()
  w.checks = [false, true]
  w.sessions = [{ result: 'READY abc fix' }]
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes('  check failed: (tests types)'))
  assert.deepEqual(w.tasks, [fixPrompt(T, WT, ITEM, BRANCH, 'devboard/check.sh failed (tests types)', LOG)])
  assert.ok(w.flights.includes('check --note a fix session: devboard/check.sh failed (tests types)'))
  assert.ok(w.steps.includes(`merge ${BRANCH}`))
})

test('still failing after its fix session: parked with why and its log, its branch kept; nothing merged', async () => {
  const w = toolsKit()
  w.checks = [false, false]
  w.sessions = [{ result: 'READY abc fix' }]
  await land(w, ITEM, BRANCH)
  const why = `devboard/check.sh failed (tests types) after a fix session (log: ${LOG})`
  assert.deepEqual(w.steps.slice(-4), ['keep left', 'drop tree', `tools-work park · ${ITEM} · ${why} · ${BRANCH}`,
    `commit work.md: parked ${ITEM}`])
  assert.equal(w.said.at(-1), `  parked "${ITEM}": ${why} (its branch: ${BRANCH})`)
  assert.equal(w.flights.at(-1), 'clear')
  assert.ok(!w.steps.some((s) => s.startsWith('merge')))
})

test('a clash with main parks it at once, no fix session; main moved with no clash: rebased, said', async () => {
  const w = toolsKit()
  w.onMainNow = false
  w.clash = ['a.ts', 'b.ts']
  await land(w, ITEM, BRANCH)
  assert.ok(w.steps.includes(`tools-work park · ${ITEM} · it clashes with main (a.ts b.ts): rebase it by hand · ${BRANCH}`))
  assert.deepEqual(w.tasks, [])
  const moved = toolsKit()
  moved.onMainNow = false
  await land(moved, ITEM, BRANCH)
  assert.equal(moved.said[0], '  rebased on main: wthead0')
})

test('what the fix session is told: files left uncommitted, or nothing committed', async () => {
  const w = toolsKit()
  w.dirtyFiles = ['a', 'b', 'c', 'd', 'e', 'f']
  w.sessions = [{ result: 'PARKED cannot' }]
  await land(w, ITEM, BRANCH)
  assert.match(w.tasks[0], /check failed there: uncommitted changes in the worktree: a b c d e \(its output/)
  const none = toolsKit()
  none.aheadCount = 0
  none.sessions = [{ result: 'FAILED fix · no idea' }]
  await land(none, ITEM, BRANCH)
  assert.match(none.tasks[0], /check failed there: nothing was committed on tools\/first-item \(/)
  assert.ok(none.steps.includes(`delete ${BRANCH}`))  // nothing on it to look at
  assert.equal(none.said.at(-1), `  parked "${ITEM}": the fix session says: fix · no idea`)
})

test('a fix session that did not finish parks; one cut off: the check again in 30 min, or once the limit resets', async () => {
  const w = toolsKit()
  w.checks = [false]
  await land(w, ITEM, BRANCH)
  assert.match(w.said.at(-1), /: the fix session did not finish \(no result line\) \(its branch/)
  const cut = toolsKit()
  cut.checks = [false, false]
  cut.sessions = [{ offline: true }, { result: 'READY abc fix' }]
  await land(cut, ITEM, BRANCH)
  assert.ok(cut.said.includes('  the fix session was cut off (the network): the check again in 30 min'))
  assert.equal(cut.slept, CUT_WAIT)
  assert.ok(cut.steps.includes(`merge ${BRANCH}`))   // the second session's fix passed
  const limited = toolsKit()
  limited.checks = [false, false]
  const limitWait = { seconds: 1500, again: 'again at 20:51 (the limit resets 20:50)' }
  limited.sessions = [{ limited: true, limitWait }, { result: 'READY abc fix' }]
  await land(limited, ITEM, BRANCH)
  assert.ok(limited.said.includes('  the usage limit stopped the fix session: the check again at 20:51 (the limit resets 20:50)'))
  assert.equal(limited.slept, 1500)
  assert.ok(limited.steps.includes(`merge ${BRANCH}`))
})

test('the merge waits while the live folder is off main or its edits are in the way, each said once', async () => {
  const w = toolsKit()
  w.lives = ['feature', 'feature', 'main', 'main']
  w.owns = [['devboard/x.ts', 'notes.md']]
  w.merges = [{ ok: false, said: 'error: Your local changes would be overwritten' }]
  await land(w, ITEM, BRANCH)
  assert.deepEqual(w.said.filter((l) => l.startsWith('  the merge waits')), ['  the merge waits: the live folder is not on main',
    '  the merge waits: your edits to devboard/x.ts in the live folder',
    '  the merge waits: error: Your local changes would be overwritten'])
  assert.ok(w.flights.includes('merge --note waits: the live folder is not on main'))
  assert.equal(w.slept, 4 * MERGE_LOOK)
  assert.deepEqual(w.steps.filter((s) => s === 'hold' || s === 'let go'), ['hold', 'let go', 'hold', 'let go'])
})

test('main moved before the merge: checked again, then merged', async () => {
  const w = toolsKit()
  w.unders = [false]
  await land(w, ITEM, BRANCH)
  assert.equal(w.steps.filter((s) => s === 'check').length, 2)
  assert.ok(w.steps.includes(`merge ${BRANCH}`))
})

test('main gained only work.md, specs or notes since the check passed: merged with no new check, said', async () => {
  const w = toolsKit()
  w.unders = [false]
  w.since = ['work.md', 'specs/x.md', 'notes/y.md', 'mockups/z.html', 'runner/charter.md']
  await land(w, ITEM, BRANCH)
  assert.equal(w.steps.filter((s) => s === 'check').length, 1)
  assert.ok(w.steps.includes(`merge ${BRANCH}`))
  assert.ok(w.said.includes('  no new check: since it passed, main gained only work.md, specs or notes'))
})

test('the first check and a check after a fix session always run, words only or not', async () => {
  const first = toolsKit()
  first.onMainNow = false
  first.since = ['work.md']
  await land(first, ITEM, BRANCH)
  assert.equal(first.steps.filter((s) => s === 'check').length, 1)
  const fixed = toolsKit()                          // passed; main gained code: failed; fixed: checked, words or not
  fixed.checks = [true, false, true]
  fixed.unders = [false]
  fixed.sessions = [{ result: 'READY abc fix' }]
  const since = [['runner/x.ts'], []]
  fixed.changedSince = () => since.shift() ?? []
  await land(fixed, ITEM, BRANCH)
  assert.equal(fixed.steps.filter((s) => s === 'check').length, 3)
  assert.equal(fixed.tasks.length, 1)
})

test('git failed to say what changed since the check passed: checked again', async () => {
  const w = toolsKit()
  w.unders = [false]
  w.since = null
  await land(w, ITEM, BRANCH)
  assert.equal(w.steps.filter((s) => s === 'check').length, 2)
})

test('words only: work.md, specs/, notes/, mockups/ and runner/charter.md; anything else is code', () => {
  assert.ok(notesOnly(['work.md', 'specs/a.md', 'notes/b.md', 'mockups/c.png', 'runner/charter.md']))
  assert.ok(notesOnly([]))
  for (const f of ['runner/x.ts', 'devboard/work.md', 'work.md.bak', 'runner/charter.mdx', 'specsheet.md', 'README.md']) {
    assert.ok(!notesOnly(['work.md', f]), f)
  }
})

test('the Done line waits while work.md is being edited in the live folder, said once', async () => {
  const w = toolsKit()
  w.editLooks = 2
  await land(w, ITEM, BRANCH)
  assert.equal(w.said.filter((l) => l.includes('an edit in progress')).length, 1)
  assert.equal(w.slept, 2 * EDIT_LOOK)
})

test('an item gone from the Queue: its Done line is there all the same, said', async () => {
  const w = toolsKit()
  w.found = false
  await land(w, ITEM, BRANCH)
  assert.ok(w.said.includes(`  work.md: no Queue item "${ITEM}": its Done line is there all the same`))
})

test('the Done line: the message after its title in one line, trailers out; none: the title', () => {
  assert.equal(summaryOf('One\tthing.\n\nAnd  more.\nSigned-off-by: x\n', 'Title'), 'One thing. And more.')
  assert.equal(summaryOf('Co-Authored-By: x\n', 'Title'), 'Title')
})

test('in the way: the live folder\'s own edits the merge would write', () => {
  assert.deepEqual(inTheWay(['a', 'b'], ['b', 'c']), ['b'])
})

test("the runner's own TypeScript in the board (its reader, the state files) restarts the runners; the rest of the board does not", async () => {
  for (const [file, restarts] of [['devboard/hooks/reader/queue.ts', true], ['devboard/hooks/statefiles.ts', true],
    ['devboard/hooks/components/card.tsx', false]]) {
    const w = toolsKit()
    w.changed = [file]
    await land(w, ITEM, BRANCH)
    assert.equal(w.steps.includes('restart'), restarts, file)
  }
})
