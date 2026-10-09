// The tools runner's loop (runner/ts/toolsloop.ts) on a made-up world: STOP-tools ends it at its top; an item built in a
// fresh worktree on its own branch, then landed (toolsland.ts); a parked item's branch name never taken again; a
// session that asks or did not finish parks; one cut off is built afresh later, not a try; no worktree stops; an empty
// queue waits; a Queue line it cannot read is said, never "empty"; the usage gate; an item that does not move, one
// built in parts; work.md groomed before each item; a STOP-tools while paused ends it before its item; a live item
// settled before STOP-tools ends it. The bash side:
// devboard/tests/test_toolsrunner.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GATE_WAIT, IDLE_WAIT } from '../pass.ts'
import { AGAIN_WAIT, buildItem, buildPrompt, freeBranch, groomTools, slugOf, toolsLoop, unreadSaid }
  from '../toolsloop.ts'
import { toolsKit, WT } from './toolskit.mjs'

const ITEM = 'First item.'

test('STOP-tools ends the loop at its top, the file gone, a live item settled first', async () => {
  const w = toolsKit()
  w.stopping = true
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said, ["started: work.md's queue, one item at a time", 'stopped (STOP-tools file)'])
  assert.deepEqual(w.steps, ['unstop'])
  assert.deepEqual(w.flights, ['done --if live --note the runners restarted on it'])   // stopped, it settles no more
})

test('an item built in a fresh worktree on its branch by one session, then landed; then the next look', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.sessions = [{ result: 'READY abc First item.' }]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.steps.slice(0, 2), ['fresh tree tools/first-item', 'session build'])
  assert.deepEqual(w.flights.slice(0, 2), ['done --if live --note the runners restarted on it',   // each pass
    `build --item ${ITEM} --branch tools/first-item --by runner`])
  assert.ok(w.said.includes(`start: ${ITEM}`))
  assert.equal(w.tasks[0], buildPrompt('PROMPT\n', WT, 'tools/first-item', 'wthead0000', ITEM))
  assert.equal(w.tasks[0], `PROMPT\n\nRUNNER NOTE: your folder is ${WT}, on branch tools/first-item, made from the ` +
    `tools' main at wthead0. Your item: ${ITEM}`)
  assert.ok(w.steps.includes('merge tools/first-item'))
})

test('a branch a parked item keeps is never taken again', () => {
  assert.equal(freeBranch({ branchExists: (b) => ['tools/x', 'tools/x-2'].includes(b) }, 'X'), 'tools/x-3')
  assert.equal(slugOf('The runner in TypeScript, step 7: the build loops.'), 'the-runner-in-typescript-step-7-the-buil')
  assert.equal(slugOf('--Ünïcode · title--'), 'n-code-title')
})

test('a session that asks parks its item with its words; one with no answer parks too', async () => {
  for (const [result, why] of [['PARKED the look is not settled', 'the build session says: the look is not settled'],
    ['', 'the build session did not finish (no result line)']]) {
    const w = toolsKit()
    w.sessions = [{ result }]
    assert.equal(await buildItem(w, ITEM), 'built')
    assert.ok(w.steps.includes(`tools-work park · ${ITEM} · ${why} · tools/first-item`), why)
    assert.ok(!w.steps.includes('check'))
  }
})

test('cut off by the usage limit or the network: nothing kept, the same item once the limit resets or in 30 min, not a try', async () => {
  const w = toolsKit()
  w.items = [ITEM, ITEM, ITEM]
  const limitWait = { seconds: 1500, again: 'again at 20:51 (the limit resets 20:50)' }
  w.sessions = [{ limited: true, limitWait }, { offline: true }, { result: 'READY abc x' }]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said.filter((l) => l.includes(': the same item again')), [
    "  the account's usage limit: the same item again at 20:51 (the limit resets 20:50)",
    '  the network, the API or the login is down: the same item again in 30 min'])
  assert.equal(w.steps.filter((s) => s === 'drop tree tools/first-item').length, 3)   // twice cut, once merged
  assert.deepEqual(w.flights.filter((f) => f === 'clear'), ['clear', 'clear'])
  assert.equal(w.slept, 1500 + AGAIN_WAIT + 3 * 30)
})

test('no worktree: stopping, said', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.fresh = false
  assert.equal(await toolsLoop(w), 'stopping')
  assert.equal(w.said.at(-1), `stopping: no worktree at ${WT} for tools/first-item (see queue.log)`)
})

test('an empty queue waits, said once; the usage gate pauses 30 min', async () => {
  const w = toolsKit()
  w.items = ['', '']
  w.gates = [false]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said.slice(1, 3), ['paused by the usage gate; looking again in 30 min, or as soon as the gate changes',
    "the tools' queue is empty: waiting for an item"])
  assert.equal(w.said.length, 4)
  assert.equal(w.slept, GATE_WAIT + 2 * IDLE_WAIT)
})

test('a line it cannot read: said once while it stays, the idle words never "empty"; gone, "empty" again', async () => {
  const w = toolsKit()
  w.items = ['', '', '']
  w.unread = ['**No number.** x', '**No number.** x', '']
  w.idling = true                                    // "empty" said before the line came
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said.slice(1, 4), [
    'the tools\' queue has a line it cannot read as an item (one begins "1. **<title>**"): **No number.** x',
    "the tools' queue holds no item it can read: waiting for one",
    "the tools' queue is empty: waiting for an item"])
  assert.equal(w.said.length, 5)
})

test('a line it cannot read beside an item it can: said, the item built', async () => {
  const w = toolsKit()
  assert.equal(unreadSaid(w, ''), '')
  assert.deepEqual(w.said, [])
  w.unread = ['- **No end']
  w.items = [ITEM]
  w.sessions = [{ result: 'READY abc First item.' }]
  await toolsLoop(w)
  assert.ok(w.said[1].endsWith('cannot read as an item (one begins "1. **<title>**"): - **No end'))
  assert.equal(w.said[2], `start: ${ITEM}`)
})

test('an item that does not move: built twice, then stopping', async () => {
  const w = toolsKit()
  w.items = [ITEM, ITEM, ITEM]
  w.sessions = [{ result: 'PARKED x' }, { result: 'PARKED x' }]
  assert.equal(await toolsLoop(w), 'stopping')
  assert.equal(w.said.at(-1), `no progress on "${ITEM}" twice: stopping`)
})

test('an item built in parts: its title the same, its text changed at each build: never stops', async () => {
  const w = toolsKit()
  w.items = [1, 2, 3, 4].map((n) => ({ title: ITEM, text: `${ITEM} Part ${n - 1} built.` }))
  w.sessions = [1, 2, 3, 4].map(() => ({ result: 'PARKED x' }))
  assert.equal(await toolsLoop(w), 'stopped')
  assert.equal(w.steps.filter((s) => s === 'session build').length, 4)
  assert.ok(!w.said.some((l) => l.startsWith('no progress')))
})

test("work.md groomed: each move said, committed; never over an edit or a merge; a failed commit restores it", () => {
  const w = toolsKit()
  w.sorted = ['2 → 1 Small.']
  groomTools(w)
  assert.deepEqual(w.said, ["  groomed the tools' queue: 2 → 1 Small."])
  assert.deepEqual(w.steps, ['commit work.md: groomed by the runner (the queue rule)'])
  const busy = toolsKit()
  busy.sorted = ['2 → 1 Small.']
  busy.busy = true
  groomTools(busy)
  assert.deepEqual([busy.said, busy.steps], [[], []])
  const failed = toolsKit()
  failed.sorted = ['2 → 1 Small.']
  failed.committed = false
  groomTools(failed)
  assert.equal(failed.steps.at(-1), 'restore work.md')
})

test('paused before its item: a STOP-tools meanwhile ends the loop, no session started', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.paused = () => true
  w.sleep = () => {                                  // pressed while it waits for Resume
    w.stopping = true
  }
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.tasks, [])
  assert.ok(w.said.includes('paused by you: no Claude session starts until Resume'))
})
