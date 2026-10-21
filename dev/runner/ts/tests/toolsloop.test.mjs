// The tools runner's loop (runner/ts/toolsloop.ts) on a made-up world: STOP-tools ends it at its top; an item built in a
// fresh worktree of the repo at main on its own branch, then landed (toolsland.ts); a parked item's branch name never taken again; a
// session that asks or did not finish parks; one cut off is built afresh later, not a try; no worktree stops; an empty
// queue waits; a Queue line it cannot read is said, never "empty"; the usage gate; an item that does not move, one
// built in parts; the tools' inbox put in work.md and work.md groomed before each item, pushed alone; a STOP-tools while paused ends it before its item; a live item
// settled before STOP-tools ends it. The bash side:
// devboard/tests/test_toolsrunner.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GATE_WAIT, IDLE_WAIT, LOCK_WAIT } from '../pass.ts'
import { POLL } from '../macwait.ts'
import { planNote } from '../plan.ts'
import { AGAIN_WAIT, buildItem, buildPrompt, freeBranch, groomTools, planPrompt, slugOf, toolsLoop, unreadSaid }
  from '../toolsloop.ts'
import { WAITS } from './mackit.mjs'
import { toolsKit, WT } from './toolskit.mjs'

const ITEM = 'First item.'
const SMALL = `1. **${ITEM}** *(S · bug)*`        // an S item: no plan session

test('STOP-tools ends the loop at its top, the file gone, a live item settled first', async () => {
  const w = toolsKit()
  w.stopping = true
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said, ["started: work.md's queue, one item at a time", 'stopped (STOP-tools file)'])
  assert.deepEqual(w.steps, ['take main', 'unstop'])                                   // the clone takes main first
  assert.deepEqual(w.flights, ['done --if live --note the runners restarted on it'])   // stopped, it settles no more
})

test('an item built in a fresh worktree on its branch by one session, then landed; then the next look', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.sessions = [{ result: 'READY abc First item.' }]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.steps.slice(0, 5), ['take main', 'queue tree main000000', 'drop tree', 'fresh tree tools/first-item',
    'session build'])
  assert.deepEqual(w.flights.slice(0, 2), ['done --if live --note the runners restarted on it',   // each pass
    `build --item ${ITEM} --branch tools/first-item --by runner`])
  assert.ok(w.said.includes(`start: ${ITEM}`))
  assert.equal(w.tasks[0], buildPrompt('PROMPT\n', WT, 'tools/first-item', 'wthead0000', ITEM))
  assert.equal(w.tasks[0], `PROMPT\n\nRUNNER NOTE: your folder is ${WT}, on branch tools/first-item, made from main ` +
    `at wthead0. Your item: ${ITEM}`)
  assert.ok(w.steps.includes('push'))
})

test("an item started moves its list's turn on", async () => {
  const w = toolsKit()
  w.sessions = [{ result: 'READY abc First item.' }]
  await buildItem(w, ITEM, SMALL)
  assert.deepEqual(w.turned, [ITEM])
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
    assert.equal(await buildItem(w, ITEM, SMALL), 'built')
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

test('another Mac holds the lock on origin: no queue change and no build while it does, said once; then the build', async () => {
  const run = async (locks) => {
    const w = toolsKit()
    w.items = [ITEM]
    w.locks = locks
    w.sessions = [{ result: 'READY abc First item.' }]
    assert.equal(await toolsLoop(w), 'stopped')
    return w
  }
  const other = 'another Mac runs the builds: mac-b since 09:40'
  const free = await run([])
  const w = await run([other, other])
  assert.deepEqual(w.said.slice(1, 3), [other, "the lock on origin is this Mac's: builds go on"])
  const work = (k) => k.steps.filter((s) => s !== 'take main')   // the clone takes main at each pass's top
  assert.deepEqual(work(w), work(free))             // the waits did nothing else: no groom, no worktree, no session
  assert.equal(w.slept, free.slept + 2 * LOCK_WAIT)
})

test('no worktree: stopping, said', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.fresh = false
  assert.equal(await toolsLoop(w), 'stopping')
  assert.equal(w.said.at(-1), `stopping: no worktree at ${WT} for tools/first-item (see queue.log)`)
})

test('cloud on: the usage gate does not hold the runner, as the build spends the cloud credit, not the week', async () => {
  const w = toolsKit()
  w.cloud = true
  w.items = ['', '']
  w.gates = [false, false]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.ok(!w.said.some((line) => line.startsWith('paused by the usage gate')))
  assert.equal(w.slept, 2 * IDLE_WAIT)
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

test('the usage gate gave a room time: the tools runner looks again a minute after it', async () => {
  const w = toolsKit()
  w.items = ['', '']
  w.gates = [false]
  w.rooms = ['11:31']
  assert.equal(await toolsLoop(w), 'stopped')
  assert.equal(w.said[1], 'paused by the usage gate; looking again about 11:32, or as soon as the gate changes')
  assert.equal(w.slept, 22 * 60 + 2 * IDLE_WAIT)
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

test("the tools' inbox put in work.md and the queue groomed, in a tree at main, pushed alone; then its files done", () => {
  const w = toolsKit()
  w.inbox = { ok: true, out: 'Small.\t01-small.item\nnot queued: 02-bad.item: no bold title first\n' }
  w.sorted = ['2 → 1 Small.']
  assert.deepEqual(groomTools(w), ['Small.'])      // pushed: the titles added
  assert.deepEqual(w.said, ['  not queued: 02-bad.item: no bold title first', '  groomed: 2 → 1 Small.'])
  assert.deepEqual(w.steps, ['queue tree main000000', 'commit work.md: queued Small.; groomed: 1 moved by the queue rule',
    'hold ship', 'push', 'let go ship', 'take 01-small.item', 'drop tree'])
  const none = toolsKit()
  assert.deepEqual(groomTools(none), [])
  assert.deepEqual([none.said, none.steps], [[], ['queue tree main000000', 'drop tree']])
  const moved = toolsKit()
  moved.sorted = ['2 → 1 Small.']
  moved.mains = [false]
  assert.deepEqual(groomTools(moved), [])           // the push lost: nothing to groom yet
  assert.equal(moved.said.at(-1), "  the tools' queue change waits: main moved under it; again at the next pass")
  assert.ok(!moved.steps.some((s) => s.startsWith('take')))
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

test('an M item: a plan session first, the build with its plan; the board\'s In flight says planning, then building', async () => {
  const w = toolsKit()
  const file = '/t/state/plans/tools-first-item.md'
  w.sessions = [{ result: `READY ${file}` }, { result: 'READY abc First item.' }]
  assert.equal(await buildItem(w, ITEM, `1. **${ITEM}** *(M · feature)* Text.`), 'built')
  assert.deepEqual(w.steps.filter((s) => s.startsWith('session')), ['session plan', 'session build'])
  assert.equal(w.tasks[0], planPrompt('PLANPROMPT\n', WT, 'tools/first-item', 'wthead0000', file, '', ITEM))
  assert.equal(w.tasks[1], buildPrompt('PROMPT\n', WT, 'tools/first-item', 'wthead0000', ITEM) +
    planNote('THE PLAN', 'PARKED '))
  assert.deepEqual(w.flights.slice(0, 3), [`build --item ${ITEM} --branch tools/first-item --by runner`,
    'build --note planning', 'build --note building'])
})

test('a build that parks on a cheaper model gets one more in a fresh worktree, on Opus; on Opus it parks at once', async () => {
  const w = toolsKit()
  w.sessions = [{ result: 'PARKED the look is open', model: 'sonnet' }, { result: 'READY abc First item.' }]
  assert.equal(await buildItem(w, ITEM, SMALL), 'built')
  assert.deepEqual(w.opts.map((o) => o.retry ?? false), [false, true])
  assert.deepEqual(w.steps.filter((s) => /^(drop tree|fresh tree|session)/.test(s)), ['fresh tree tools/first-item',
    'session build', 'drop tree tools/first-item', 'fresh tree tools/first-item', 'session build',
    'drop tree tools/first-item'])                                // the last: after the landing
  const opus = toolsKit()
  opus.sessions = [{ result: 'PARKED the look is open' }]
  await buildItem(opus, ITEM, SMALL)
  assert.equal(opus.opts.length, 1)
})

test('the loop grooms after the inbox, with the titles added once pushed', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.inbox = { ok: true, out: 'Small.\t01-small.item\n' }
  w.sessions = [{ result: 'PARKED x' }]
  await toolsLoop(w)
  assert.deepEqual(w.grooms[0], ['Small.'])
})

test('a ticket session waits for the Mac: no item starts and no check lands until it ends, said once', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.sessions = [{ result: 'READY abc First item.' }]
  w.macs = [[WAITS], [WAITS], [], [WAITS], []]         // before the build, then before the check
  const sleep = w.sleep
  w.sleep = (s) => {
    w.steps.push(`sleep ${s}`)
    sleep(s)
  }
  assert.equal(await toolsLoop(w), 'stopped')
  const at = (step) => w.steps.indexOf(step)
  assert.ok(at('sleep 10') < at('session build') && at('session build') < w.steps.lastIndexOf('sleep 10'))
  assert.ok(w.steps.lastIndexOf('sleep 10') < at('check'))
  assert.equal(w.steps.filter((s) => s === 'sleep 10').length, 3)
  assert.deepEqual(w.said.filter((l) => /holds|goes on/.test(l)),
    ['  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits', '  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits'])
  assert.equal(w.slept >= 3 * POLL, true)
})

test('no ticket session waits: the tools runner goes on, nothing said about it', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.sessions = [{ result: 'READY abc First item.' }]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said.filter((l) => /holds|goes on/.test(l)), [])
})
