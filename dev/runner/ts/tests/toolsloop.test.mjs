// The tools runner's loop (runner/ts/toolsloop.ts) on a made-up world: STOP-tools ends it at its top; an item built in a
// fresh worktree of the repo at main on its own branch, then landed (toolsland.ts); a parked item's branch name never taken again; a
// session that asks or did not finish parks; one cut off is built afresh later, not a try; no worktree stops; an empty
// queue waits; a Queue line it cannot read is said, never "empty"; the usage gate; an item that does not move, one
// built in parts; the queue moved out of work.md once at the start (pushed alone), the groom told of the files added
// since the last look; a STOP-tools while paused ends it before its item; a live item settled before STOP-tools ends it. The bash side:
// toolsreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GATE_WAIT, IDLE_WAIT, LOCK_WAIT } from '../pass.ts'
import { POLL } from '../macwait.ts'
import { planNote } from '../plan.ts'
import { AGAIN_WAIT, buildItem, buildPrompt, freeBranch, itemNote, planPrompt, slugOf, sortArchive, toolsLoop,
  unreadSaid } from '../toolsloop.ts'
import { WAITS } from './mackit.mjs'
import { toolsKit, WT } from './toolskit.mjs'

const ITEM = 'First item.'
const SMALL = `1. **${ITEM}** *(S · bug)*`        // an S item: no plan session

test('STOP-tools ends the loop at its top, the file gone, a live item settled first', async () => {
  const w = toolsKit()
  w.stopping = true
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said, ['started: the queue folder, one item at a time', 'stopped (STOP-tools file)'])
  assert.deepEqual(w.steps, ['take main', 'unstop'])                                   // the clone takes main first
  assert.deepEqual(w.flights, ['done --if live --note the runners restarted on it'])   // stopped, it settles no more
})

test('an item built in a fresh worktree on its branch by one session, then landed; then the next look', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.sessions = [{ result: 'READY abc First item.' }]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.steps.slice(0, 4), ['take main', 'unarchive', 'fresh tree tools/first-item', 'session build'])
  assert.deepEqual(w.flights.slice(0, 2), ['done --if live --note the runners restarted on it',   // each pass
    `build --item ${ITEM} --branch tools/first-item --by runner`])
  assert.ok(w.said.includes(`start: ${ITEM}`))
  const note = itemNote(w.t, 'x.item', '/t/state/items/tools-x.item')
  assert.equal(w.tasks[0], buildPrompt('PROMPT\n', WT, 'tools/first-item', 'wthead0000', ITEM, note))
  assert.equal(w.tasks[0], `PROMPT\n\nRUNNER NOTE: your folder is ${WT}, on branch tools/first-item, made from main ` +
    `at wthead0. Your item: ${ITEM} Your item's text: /c/pr-watch/dev/queue/tools/x.item (read only); to change it (a ` +
    'part built, a new title) write its whole new text to /t/state/items/tools-x.item.')
  assert.ok(w.steps.includes('push'))
})

test("the note names a pair's JSON and says where its words are", () => {
  assert.equal(itemNote('/c/dev', 'x.json'), " Your item's text: /c/dev/queue/tools/x.json (read only; a pair: its words are in the file its content " +
    'names, under /c/dev/queue/items/).')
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
    w.itemFile = '/t/queue/tools/first-item.item'
    w.sessions = [{ result }]
    assert.equal(await buildItem(w, ITEM, SMALL), 'built')
    assert.ok(w.steps.includes(`queue parked ${ITEM} · ${why}; its branch: tools/first-item`), why)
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
    '  the network or the API is down: the same item again in 30 min'])
  assert.equal(w.steps.filter((s) => s === 'drop tree tools/first-item').length, 3)   // twice cut, once merged
  assert.deepEqual(w.flights.filter((f) => f === 'clear'), ['clear', 'clear'])
  assert.equal(w.slept, 1500 + AGAIN_WAIT + 3 * 30)
})

test('cut off by the login: nothing kept, the same item at once (the login wait holds its start), no nap, not a try', async () => {
  const w = toolsKit()
  w.items = [ITEM, ITEM]
  w.sessions = [{ login: true }, { result: 'READY abc x' }]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said.filter((l) => l.includes(': the same item again')), ['  the login failed: the same item again once it works'])
  assert.equal(w.steps.filter((s) => s === 'drop tree tools/first-item').length, 2)   // once cut, once merged
  assert.equal(w.slept, 2 * 30)                       // only the pauses between two items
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

const ASKED = { name: 'b.item', title: 'Asked.', text: '**Asked.** *(S · bug)*' }

test('VIP: its item built first under a closed gate, no gate pause said, then its mark dropped', async () => {
  const w = toolsKit()
  w.gates = [false]
  w.req = ASKED
  w.items = ['First item.']
  w.sessions = [{ result: 'READY abc Asked.' }]
  assert.equal(await toolsLoop(w), 'stopped')
  const asked = w.said.indexOf('start: Asked.')
  assert.ok(asked >= 0 && asked < w.said.indexOf('start: First item.'))
  assert.ok(!w.said.slice(0, asked).some((line) => line.startsWith('paused by the usage gate')))
  const at = (s) => w.steps.findIndex((x) => x.startsWith(s))
  assert.ok(at('session build') >= 0 && at('session build') < at('vip done b.item'))
  assert.equal(w.req, null)
  assert.equal(w.said.filter((l) => l === 'VIP "Asked." builds past the shut usage gate').length, 1, 'said once, for the board to keep the pause')
  assert.ok(w.said.indexOf('VIP "Asked." builds past the shut usage gate') < asked)
})

test('an open gate says nothing of a VIP past it', async () => {
  const w = toolsKit()
  w.req = ASKED
  w.sessions = [{ result: 'READY abc Asked.' }]
  assert.equal(await toolsLoop(w), 'stopped')
  assert.ok(!w.said.some((l) => l.includes('past the shut usage gate')))
})

test('VIP: a build cut off by the usage limit keeps its mark', async () => {
  const w = toolsKit()
  w.req = ASKED
  w.sessions = [{ limited: true, stop: true }]
  await toolsLoop(w)
  assert.ok(!w.steps.some((s) => s.startsWith('vip done')))
  assert.equal(w.req, ASKED)
})

test('VIP: its "pause here" holds it (a VIP skips only the automatic waits)', async () => {
  const w = toolsKit()
  w.pauseHere = (item) => item === 'Asked.' && (w.stopping = true)   // as the real one it becomes a Pause; here STOP ends the run
  w.req = ASKED
  await toolsLoop(w)
  assert.ok(!w.said.includes('start: Asked.'))
  assert.equal(w.req, ASKED)
})

test('no worktree: stopping, said', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.fresh = false
  assert.equal(await toolsLoop(w), 'stopping')
  assert.equal(w.said.at(-1), `stopping: no worktree at ${WT} for tools/first-item (see queue.log)`)
})

test('Antigravity on: the usage gate is not asked, as its builds spend none of the Claude week', async () => {
  const w = toolsKit()
  w.agy = true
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
  assert.deepEqual(w.said.slice(1, 4), ['paused by the usage gate; looking again in 30 min, or as soon as the gate changes',
    'gate open: going on', "the tools' queue is empty: waiting for an item"])
  assert.equal(w.said.length, 6)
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
  w.unread = ['no-number.item', 'no-number.item', '']
  w.idling = true                                    // "empty" said before the line came
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said.slice(1, 4), [
    'the tools\' queue has a file it cannot read as an item (its first line begins "**<title>**"): no-number.item',
    "the tools' queue holds no item it can read: waiting for one",
    "the tools' queue is empty: waiting for an item"])
  assert.equal(w.said.length, 6)
})

test('a line it cannot read beside an item it can: said, the item built', async () => {
  const w = toolsKit()
  assert.equal(unreadSaid(w, ''), '')
  assert.deepEqual(w.said, [])
  w.unread = ['no-end.item']
  w.items = [ITEM]
  w.sessions = [{ result: 'READY abc First item.' }]
  await toolsLoop(w)
  assert.ok(w.said[1].endsWith('cannot read as an item (its first line begins "**<title>**"): no-end.item'))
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

test("the archive is sorted at the start: the first line of what the sort printed goes to queue.log; 'already sorted' says nothing", () => {
  const w = toolsKit()
  w.sorted = 'tools: 28 cut, 7 replaced or merged\nparked: One thing.'
  sortArchive(w)
  assert.deepEqual(w.said, ['tools: 28 cut, 7 replaced or merged'])
  const done = toolsKit()
  sortArchive(done)
  assert.deepEqual(done.said, [])
})

test('the loop sorts the archive once at its start, before the first item, and not again at the next pass; never migrate or tools-work', async () => {
  const w = toolsKit()
  w.items = [ITEM, ITEM]
  w.sessions = [{ result: 'PARKED x' }, { result: 'READY abc First item.' }]
  await toolsLoop(w)
  assert.equal(w.steps.filter((s) => s === 'unarchive').length, 1)
  assert.ok(w.steps.indexOf('unarchive') < w.steps.indexOf('fresh tree tools/first-item'))
  assert.ok(!w.steps.some((s) => s === 'migrate' || s.startsWith('tools-work') || s === 'work tree'))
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

test('the loop grooms with the titles of the files added since the last look, before it picks the first', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.news = [['Small.']]
  w.sessions = [{ result: 'PARKED x' }]
  await toolsLoop(w)
  assert.deepEqual(w.grooms[0], ['Small.'])
})

test('the build and plan sessions are told where the item\'s words are; a part file is cleared before the build', async () => {
  const w = toolsKit()
  w.part = 'a part left by a build cut short'
  w.sessions = [{ result: 'READY abc First item.' }]
  await buildItem(w, ITEM, SMALL, 'first-item.item')
  assert.ok(w.tasks[0].endsWith(' Your item\'s text: /c/pr-watch/dev/queue/tools/first-item.item (read only); to change it ' +
    '(a part built, a new title) write its whole new text to /t/state/items/tools-x.item.'))
  assert.equal(w.part, '')
  const m = toolsKit()
  const file = '/t/state/plans/tools-first-item.md'
  m.sessions = [{ result: `READY ${file}` }, { result: 'READY abc First item.' }]
  await buildItem(m, ITEM, `**${ITEM}** *(M · feature)* Text.`, 'first-item.item')
  assert.ok(m.tasks[0].endsWith(` Your item: ${ITEM} Your item's text: /c/pr-watch/dev/queue/tools/first-item.item (read only).`))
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

test('a file in the old tools inbox goes through queue-add before the groom; a refused one is said with its why', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.old = [{ name: 'a.item', title: 'Tagged.' }, { name: 'b.item', title: 'Untagged.', why: 'no *(size · kind)* tag' }]
  w.sessions = [{ result: 'PARKED x' }]
  await toolsLoop(w)
  assert.deepEqual(w.steps.filter((s) => s.startsWith('take old')), ['take old a.item', 'take old b.item'])
  assert.ok(w.said.includes('  taken from the old inbox: Tagged.'))
  assert.ok(w.said.includes('  not taken from the old inbox: Untagged.: no *(size · kind)* tag'))
})

test('an empty old inbox does nothing', async () => {
  const w = toolsKit()
  w.items = [ITEM]
  w.sessions = [{ result: 'PARKED x' }]
  await toolsLoop(w)
  assert.deepEqual(w.steps.filter((s) => s.startsWith('take old')), [])
})

test('an idle tools runner whose code changed asks for its restart and ends, said once', async () => {
  const w = toolsKit()
  w.items = ['', '', '']
  w.codes = ['a', 'b']
  assert.equal(await toolsLoop(w), 'stopped')
  assert.deepEqual(w.said.slice(1), ["the tools' queue is empty: waiting for an item",
    'its code changed: it starts again on the new files'])
  assert.equal(w.restarts, 1)
})

test('an idle tools runner whose code is the same naps on and asks for no restart', async () => {
  const w = toolsKit()
  w.items = ['', '']
  assert.equal(await toolsLoop(w), 'stopped')
  assert.equal(w.restarts, 0)
})

test('a stopped tools runner is not restarted when its code changed', async () => {
  const w = toolsKit()
  w.items = ['']
  w.codes = ['a', 'b']
  w.sleep = () => {
    w.stopping = true                                // STOP-tools came during the nap
  }
  assert.equal(await toolsLoop(w), 'stopped')
  assert.equal(w.restarts, 0)
})

// The maintainer, 2026-11-01: a mark made during a Pause wait goes first when the pause clears
for (const marked of [true, false]) {
  test(`a Pause that clears picks again: ${marked ? 'the VIP marked during the wait goes first' : 'with no mark the first item starts'}`, async () => {
    const w = toolsKit()
    w.items = ['First item.']
    w.sessions = [{ result: 'READY abc x', stop: true }]
    let waited = false
    w.paused = () => !waited
    w.sleep = () => {
      waited = true
      if (marked) w.req = ASKED
    }
    await toolsLoop(w)
    const first = w.said.find((l) => l.startsWith('start: '))
    assert.equal(first, marked ? 'start: Asked.' : 'start: First item.')
  })
}
