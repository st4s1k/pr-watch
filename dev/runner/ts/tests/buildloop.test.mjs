// The feature, bug and tests runners' loop (runner/ts/buildloop.ts) on a made-up world: an item built, shipped beside the next
// build, the next one built on it; the queue empty, STOP, the usage gate, an empty Bugs list; two parks in a row, a ship
// that failed, an item that does not move, one built in parts; the replay onto a fixed item before, a park when it does
// not replay; WAITING, the usage limit, the network, a build that did not finish; a commit shipped first; the build
// prompt word for word; the inbox's new items named to the groom, nothing pushed to main before a build (the queue is
// a folder); what the build folder has uncommitted kept on a branch before each build.
// The bash side: buildreal.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { aloneOf, CARGO_NOTE } from '../cargo.ts'
import { buildLoop, buildPrompt, foldNote, NET_WAIT, planPrompt } from '../buildloop.ts'
import { LEFT_BEFORE } from '../keep.ts'
import { NO_RESET } from '../limitwait.ts'
import { GATE_WAIT, IDLE_WAIT, LOCK_WAIT } from '../pass.ts'
import { planNote } from '../plan.ts'
import { POLL } from '../macwait.ts'
import { TESTS_NOTE } from '../testbatch.ts'
import { TESTS_HEAD, testsSection } from '../testrules.ts'
import { LOOK } from '../waits.ts'
import { asked, WAITS } from './mackit.mjs'

const STOP = '/s/STOP'
const DEV = '/w/pr-watch-work/dev'

// A made-up runner: the first item of each pass (its title, or [title, body]; none left: STOP comes),
// each session's end, each ship's answer, the gate's answers, the lines the next apply prints, what each keep before a
// build found (none left: nothing to keep); a session with stop: true presses STOP as it ends. What it did in w.steps,
// said in w.said, slept in w.slept (seconds in all), each keep in w.kept
function world({ items = [], sessions = [], ships = [], gates = [], gateFiles = [], rooms = [], lane = '', inbox = [],
  left = [], locks = [], bugs = [], } = {}) {
  const step = (s) => w.steps.push(s)
  const w = {
    lane, stop: STOP, dev: DEV, list: lane === 'bugs' ? 'Bugs' : 'Queue',
    size: 'S',                                       // every item's size: an S item has no plan session
    steps: [], said: [], turned: [], tasks: [], slept: 0, stopping: false, idling: false, shipped: '', replays: [], parks: true,
    titles: [], kept: [],                            // the title each ship and park was handed; each keep
    bugCounts: [],                                   // the Bugs queue's size at each look (the last one stays)
    bugsQueued: () => (w.bugCounts.length > 1 ? w.bugCounts.shift() : w.bugCounts[0] ?? 0),
    markBugs: (n) => w.marks.push(n),               // what the board is told each look
    marks: [],
    came: (file) => file === STOP && w.stopping,
    stopped: () => '',
    paused: () => false,
    vips: [],                                        // the VIP marks, in mark order: { item, title } (vip.ts)
    pasts: [],                                       // each ship's "past Bugs" flag
    vipItem: () => w.vips[0] ?? null,
    vipDone: (item) => {
      step('vip done')
      w.vips = w.vips.filter((m) => m.item !== item)
    },
    red: () => null,
    macs: [],                                        // the ticket sessions that wait for the Mac at each look (mackit.mjs)
    macWaits: () => asked(w.macs),
    say: (line) => w.said.push(line),
    sweeps: [],                                      // each target-sweep call: its verb, folder and the sessions run before it
    sweep: (verb, folder) => w.sweeps.push(`${verb} ${folder} ${w.tasks.length}`),
    sleep: (s) => {
      w.slept += s
    },
    devTree: () => step('dev tree'),
    unstop: () => step('unstop'),
    gate: () => gates.shift() ?? true,
    lock: () => locks.shift() ?? '',                 // the lock on origin: why it waits; none left: held
    gateFile: () => gateFiles.shift() ?? '',
    room: () => rooms.shift() ?? '',                 // the room time of the gate's note ('' none)
    now: () => new Date(2026, 9, 20, 11, 10),        // Tue 2026-10-20 11:10
    groom: async (list) => step(`groom ${list} ${inbox.splice(0).map((l) => l.split('\t')[0]).join('; ')}`.trim()),   // the groom after an add
    turn: (item) => w.turned.push(item),             // the list's turn moves on past the item started
    fetch: () => {},
    onMain: (sha) => (w.onMainShas ?? []).includes(sha),   // the commits already on origin/main
    mainHead: () => w.head ?? 'main0',
    applyInbox: () => ({ ok: true, out: '' }),      // the titles added reach the groom as buildworld's folderAdded does
    subject: (sha) => `WORK.md: queued (${sha})`,
    rechecks: [],                                    // the tests runner's recheck of each item: the tests still failing
    commitSubjects: [],                              // the subjects of a batch's commits
    recheck: (sha, tests) => (step(`recheck ${sha} ${tests.join(' ')}`), w.rechecks.shift() ?? tests),
    dropItem: (title, why) => step(`drop ${title}: ${why}`),
    subjects: () => w.commitSubjects,
    workAt: (sha) => {
      step(`base ${sha}`)                            // the list is read at that base
      if (w.rawWork) return w.rawWork                // a fixed list (an empty one too): the session's stop ends the run
      const item = items.shift()
      if (item === undefined) w.stopping = true
      const [title, body] = Array.isArray(item) ? item : [item, 'x']
      const asked = w.vips.map((m) => ({ title: m.title, text: `**${m.title}** *(${w.size} · bug)* x` }))   // the VIP items are in the list too
      return title ? [{ title, text: `**${title}** *(${w.size} · bug)* ${body}` }, ...asked] : []
    },
    idle: () => w.idling,
    codes: ['a'], restarts: 0,                       // the code stamp at each look (the last stays); restarts asked
    code: () => (w.codes.length > 1 ? w.codes.shift() : w.codes[0]),
    restartMe: () => {
      w.restarts++
    },
    setIdle: (on) => {
      w.idling = on
    },
    pauseHere: (item) => (w.pauseHereAt ? item === w.pauseHereAt : false),
    pull: () => {},
    prompt: () => 'PROMPT\n',
    testRules: (base) => `RULES@${base}`,
    planFile: (slug) => `/t/state/plans/${lane || 'runner'}-${slug}.md`,
    planPrompt: () => 'PLANPROMPT\n',
    read: () => w.plan,
    plan: 'THE PLAN',                                // what a plan file holds when read
    opts: [],                                        // each session's opts
    session: async (task, label, opts = {}) => {
      step(`session ${label}`)
      w.tasks.push(task)
      w.opts.push(opts)
      const end = { result: '', answer: '/t/a.txt', limited: false, offline: false, login: false, limitWait: NO_RESET, model: 'opus',
        ...sessions.shift() }
      if (end.stop) w.stopping = true
      return end
    },
    ship: (sha, title, past) => {
      step(`ship ${sha}`)
      w.pasts.push(!!past)
      w.titles.push(title)
      const answer = ships.shift() ?? 'shipped'
      const marked = w.vips.some((m) => m.title === title)
      if (answer === 'shipped' && marked) {              // queuedir done drops the shipped item's mark; a held ship keeps it
        step('vip done')
        w.vips = w.vips.filter((m) => m.title !== title)
      }
      w.shipped = answer === 'shipped' ? sha : answer === 'parked' ? 'main-after-park' : w.shipped
      return Promise.resolve(answer)
    },
    lastShipped: () => w.shipped,
    replay: async (dir, sha, onto, from) => {
      step(`replay ${dir} ${sha} onto ${onto} from ${from}`)
      return w.replays.shift() ?? `${sha}'`
    },
    park: (sha, why, title) => (step(`park ${sha}: ${why}`), w.titles.push(title), w.parks),
    retryAlone: (title, why) => (step(`retry ${title}: ${why}`), w.titles.push(title), true),
    partPath: () => '',
    setAside: (base) => step(`set aside ${base}`),
    keepWork: (dir, name, why) => (w.kept.push(`${dir} ${name} · ${why}`), left.shift() ?? null),
    agyOn: () => w.agy,
  }
  return w
}

const ready = (sha, title = 'x') => ({ result: `READY ${sha} ${title}` })

test('an item built on main and shipped beside the next pass; the queue empty: it waits for one, then the STOP ends it', async () => {
  const w = world({ items: ['First.', ''], sessions: [ready('sha1', 'First.')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.steps, ['dev tree', 'groom Queue', 'base main0', 'session build', 'ship sha1',
    'groom Queue', 'base sha1', 'groom Queue', 'base main0', 'unstop'])
  assert.deepEqual(w.said, ['start: First.', 'no features queued: waiting for one', 'STOP file: the wait ends', 'stopped (STOP file)'])
  assert.equal(w.tasks[0], buildPrompt('PROMPT\n', 'main0', DEV, '', 'RULES@main0', 'First.'))
})

test('the next item builds on the one being shipped, said so', async () => {
  const w = world({ items: ['First.', 'Second.', ''], sessions: [ready('sha1'), ready('sha2')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.ok(w.said.includes('start: Second. (while the item before is tested)'))
  assert.match(w.tasks[1], /build on commit sha1, not origin\/main: `git -C \.\.\/pr-watch-work\/dev checkout -B <branch> sha1`/)
  assert.ok(w.steps.includes('ship sha2'))
})

test('a builder skips the item the other one builds: its claim is refused, the next pass leaves it out', async () => {
  const w = world({ items: ['First.', 'Second.', ''], sessions: [ready('sha1', 'Second.')] })
  w.claim = (item) => item !== 'First.'
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.tasks.length, 1)
  assert.match(w.tasks[0], /Your item: Second\./)
  assert.ok(w.tasks.every((t) => !t.includes('First.')) && !w.said.includes('start: First.'))
})

test('the turn moves on at start, never on a pause-here pick', async () => {
  const w = world({ items: ['First.', 'Second.'], sessions: [ready('sha1')] })
  w.pauseHereAt = 'Second.'
  await buildLoop(w, '')
  assert.deepEqual(w.turned, ['First.'])
})

test('a lane at its pause-here waits any number of looks: no \"no progress\" stop; the line taken away, it builds', async () => {
  const w = world({ items: [...Array(7).fill('First.'), ''], sessions: [ready('sha1')] })   // the item is read at each look
  let looks = 0
  w.pauseHere = (item) => item === 'First.' && ++looks <= 6   // six looks at the line, then the × takes it away
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(looks, 7)
  assert.ok(w.said.includes('start: First.') && !w.said.some((l) => l.startsWith('no progress')))
})

test('STOP: the item being shipped finishes first, then stopped and the STOP file gone', async () => {
  const w = world({ items: ['First.'], sessions: [{ ...ready('sha1'), stop: true }] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.steps.slice(-2), ['ship sha1', 'unstop'])
  assert.equal(w.said.at(-1), 'stopped (STOP file)')
})

test('two items parked in a row by their ships: stopping; one shipped between counts again from 0', async () => {
  const w = world({ items: ['A.', 'B.', 'C.'], sessions: [ready('a'), ready('b'), ready('c')], ships: ['parked', 'parked'] })
  assert.equal(await buildLoop(w, ''), 'stopping')
  assert.equal(w.said.at(-1), 'stopping: two items parked in a row')
  assert.ok(w.steps.includes(`replay ${DEV} b onto main-after-park from a`))   // the item before parked: moved onto main
  const again = world({ items: ['A.', 'B.', 'C.', ''], sessions: [ready('a'), ready('b'), ready('c')],
    ships: ['parked', 'shipped', 'parked'] })
  assert.equal(await buildLoop(again, ''), 'stopped')
})

test('a ship that failed stops the runner once the next build ended', async () => {
  const w = world({ items: ['A.', 'B.'], sessions: [ready('a'), ready('b')], ships: ['stopping'] })
  assert.equal(await buildLoop(w, ''), 'stopping')
  assert.equal(w.said.at(-1), 'stopping: the item being tested failed')
  assert.ok(!w.steps.includes('ship b'))
})

test('a ship whose push could not land: stopping, and the line says so', async () => {
  const w = world({ items: ['A.', 'B.'], sessions: [ready('a'), ready('b')], ships: ['unpushed'] })
  assert.equal(await buildLoop(w, ''), 'stopping')
  assert.equal(w.said.at(-1), 'stopping: the push could not land')
})

test('an item that does not move: built twice, then stopping', async () => {
  const w = world({ items: ['A.', 'A.', 'A.'], sessions: [ready('a1'), ready('a2')] })
  assert.equal(await buildLoop(w, ''), 'stopping')
  assert.equal(w.said.at(-1), 'no progress on "A." twice: stopping')
  assert.equal(w.steps.filter((s) => s === 'session build').length, 2)
})

test('an item built in parts, its title the same: each part writes "Part N built" in it, so its text moves: never stops', async () => {
  const parts = [['A.', 'Five parts.'], ['A.', 'Five parts. Part 1 built.'], ['A.', 'Five parts. Part 1 built. Part 2 built.'],
    ['A.', 'Five parts. Part 1 built. Part 2 built. Part 3 built.'],
    ['A.', 'Five parts. Part 1 built. Part 2 built. Part 3 built. Part 4 built.']]
  const w = world({ items: [...parts, ''], sessions: parts.map((_, n) => ready(`a${n}`)) })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.steps.filter((s) => s === 'session build').length, 5)
  assert.ok(!w.said.some((l) => l.startsWith('no progress')))
})

test('an item whose text changed once, then stays: built twice more, then stopping', async () => {
  const w = world({ items: [['A.', 'x'], ['A.', 'x Part 1 built.'], ['A.', 'x Part 1 built.'], ['A.', 'x Part 1 built.']],
    sessions: [ready('a1'), ready('a2'), ready('a3')] })
  assert.equal(await buildLoop(w, ''), 'stopping')
  assert.equal(w.said.at(-1), 'no progress on "A." twice: stopping')
  assert.equal(w.steps.filter((s) => s === 'session build').length, 3)
})

test('the item before got a fix: the next one is replayed onto it; one that does not replay is parked, the queue goes on', async () => {
  const w = world({ items: ['A.', 'B.', 'C.', ''], sessions: [ready('a'), ready('b'), ready('c')] })
  w.ship = (sha) => {                               // a's fix session amended it: a2 went to main
    w.steps.push(`ship ${sha}`)
    w.shipped = sha === 'a' ? 'a2' : sha
    return Promise.resolve('shipped')
  }
  w.replays = ['', 'c2']
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.ok(w.steps.includes(`replay ${DEV} b onto a2 from a`))
  assert.ok(w.steps.includes('park b: it does not rebase onto main after the item before it was fixed or parked'))
  assert.ok(w.steps.includes('base main0'))         // after the park: from main again
  assert.ok(w.steps.includes('ship c'))
})

test('the ship and the park are handed the title the build started with (a build may rename its item)', async () => {
  const w = world({ items: ['A.', 'B.', ''], sessions: [ready('a', 'A, renamed.'), ready('b', 'B, renamed.')] })
  w.ship = (sha, title) => (w.titles.push(title), (w.shipped = 'fixed'), Promise.resolve('shipped'))
  w.replays = ['']
  assert.equal(await buildLoop(w, 'first0'), 'stopped')
  assert.deepEqual(w.titles, ['', 'A.', 'B.'])      // the commit shipped first has none: its subject names it
})

test('an item that does not replay and cannot be parked: stopping', async () => {
  const w = world({ items: ['A.', 'B.'], sessions: [ready('a1234567'), ready('b1234567')] })
  w.ship = (sha) => (w.steps.push(`ship ${sha}`), (w.shipped = 'fixed'), Promise.resolve('shipped'))
  w.replays = ['']
  w.parks = false
  assert.equal(await buildLoop(w, ''), 'stopping')
  assert.equal(w.said.at(-1), 'stopping: b123456 does not rebase onto the fixed item before')
})

test("a built item and a parked one: each build's files stamped before its session and swept after it", async () => {
  const w = world({ items: ['A.', 'B.', ''], sessions: [ready('a'), { result: 'WAITING B. · q' }] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.sweeps, [`stamp ${DEV} 0`, `used ${DEV} 1`, `stamp ${DEV} 1`, `used ${DEV} 2`])
})

test('WAITING: the item parked with its question, not a park toward two, the next item built', async () => {
  const w = world({ items: ['A.', 'B.', 'C.', ''],
    sessions: [{ result: 'WAITING A. · q1' }, { result: 'WAITING B. · q2' }, ready('c')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.ok(w.steps.includes('park -: waits for the maintainer: q1'))
  assert.ok(w.steps.includes('park -: waits for the maintainer: q2'))
  assert.deepEqual(w.titles.slice(0, 2), ['A.', 'B.'])
})

test('WAITING without a question or a park that fails: said, the runner stops', async () => {
  const w = world({ items: ['A.', ''], sessions: [{ result: 'WAITING A.' }] })
  w.parks = false
  assert.equal(await buildLoop(w, ''), 'stopping')
  assert.ok(w.steps.includes('park -: waits for the maintainer: no question given'))
  assert.equal(w.said.at(-1), 'stopping: could not park A.')
})

test("the usage limit: the same item once it resets, not a try; the network: in 5 min, then 10; set aside each time", async () => {
  const cut = (how) => ({ result: '', [how]: true })
  const resets = { result: '', limited: true, limitWait: { seconds: 1500, again: 'again at 20:51 (the limit resets 20:50)' } }
  const w = world({ items: ['A.', 'A.', 'A.', 'A.', 'A.', ''],
    sessions: [resets, cut('limited'), cut('offline'), cut('offline'), ready('a')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.filter((l) => l.startsWith('  the')), [
    "  the account's usage limit: the same item again at 20:51 (the limit resets 20:50)",
    "  the account's usage limit: the same item again in 30 min",
    '  the network or the API is down: the same item again in 5 min',
    '  the network or the API is down: the same item again in 10 min'])
  assert.equal(w.steps.filter((s) => s === 'set aside main0').length, 4)
  assert.equal(w.slept, 1500 + NO_RESET.seconds + NET_WAIT + 2 * NET_WAIT + 30 + IDLE_WAIT)   // and 30 s after the item that shipped
})

test('cut off by the login: the same item at once, set aside, no wait, no stop, no park', async () => {
  const w = world({ items: ['A.', 'A.', ''], sessions: [{ result: '', login: true }, ready('a')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.filter((l) => l.startsWith('  the')), ['  the login failed: the same item again once it works'])
  assert.equal(w.steps.filter((s) => s === 'set aside main0').length, 1)
  assert.ok(!w.said.some((l) => l.startsWith('stopping')))
  assert.equal(w.slept, 30 + IDLE_WAIT)                           // only the 30 s after the item that shipped
})

test("the inbox's new items are named to the groom before the build; nothing is pushed to main for them", async () => {
  for (const [end, ship] of [[{ result: '' }, ''], [{ limited: true }, ''], [ready('a'), 'parked']]) {
    const w = world({ items: ['A.', ''], sessions: [end, ready('a')], ships: [ship || 'shipped'], inbox: ['New.\t01-new.item'] })
    await buildLoop(w, '')
    assert.deepEqual(w.steps.slice(1, 4), ['groom Queue New.', 'base main0', 'session build'])
    assert.ok(!w.steps.some((s) => s.startsWith('push')))
  }
  const failed = world({ items: ['A.'], sessions: [{ result: '' }] })
  assert.equal(await buildLoop(failed, ''), 'stopping')
  assert.equal(failed.said.at(-1), 'stopping: the build session did not finish')
})

test('the usage gate: the item being shipped waited for, then 30 min; asked again after', async () => {
  const w = world({ items: [''], gates: [false] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.said[0], 'paused by the usage gate; looking again in 30 min, or as soon as the gate changes')
  assert.equal(w.slept, GATE_WAIT + IDLE_WAIT)
})

// The maintainer, 2026-10-20: "room about 11:31" shown at 11:51 while paused: the runner slept 30 min past the room time
test('the usage gate gave a room time: it looks again a minute after it, not after 30 min', async () => {
  const w = world({ items: [''], gates: [false], rooms: ['11:31'] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.said[0], 'paused by the usage gate; looking again about 11:32, or as soon as the gate changes')
  assert.equal(w.slept, 22 * 60 + IDLE_WAIT)
})

test('the usage gate: a room time over 30 min away, or none, keeps the 30 min; one already past, a look', async () => {
  for (const [room, seconds, words] of [['13:40', GATE_WAIT, 'in 30 min'], ['', GATE_WAIT, 'in 30 min'], ['Thu 14:20', GATE_WAIT, 'in 30 min'],
    ['11:05', LOOK, 'about 11:10'], ['Tue 11:30', 21 * 60, 'about 11:31']]) {
    const w = world({ items: [''], gates: [false], rooms: [room] })
    assert.equal(await buildLoop(w, ''), 'stopped')
    assert.equal(w.said[0], `paused by the usage gate; looking again ${words}, or as soon as the gate changes`, room)
    assert.equal(w.slept, seconds + IDLE_WAIT, room)
  }
})

test('another Mac holds the lock on origin: no build, said once while it stays, again 5 min later; then it builds', async () => {
  const other = 'another Mac runs the builds: mac-b since 09:40'
  const w = world({ items: ['First item.'], locks: [other, other], sessions: [{ ...ready('a'), stop: true }] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.slice(0, 3), [other, "the lock on origin is this Mac's: builds go on", 'start: First item.'])
  assert.equal(w.slept, 2 * LOCK_WAIT)
  assert.equal(w.tasks.length, 1)
})

test('the usage gate switched off while it waits: the wait ends at the next look, not after 30 min', async () => {
  const w = world({ items: [''], gates: [false], gateFiles: ['{"points":21,"on":true}', '{"points":21,"on":true}', '{"points":21,"on":false}'] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.slept, 2 * LOOK + IDLE_WAIT)
  assert.ok(w.said.includes('gate changed: going on'))
})

test('the usage gate opens by itself after its wait: one line says so, for the board to end the pause', async () => {
  const w = world({ items: [''], gates: [false] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.ok(w.said.includes('gate open: going on'))
})

test('a STOP while the gate waits ends the wait at the next look and says so', async () => {
  const w = world({ items: [''], gates: [false] })
  w.sleep = (s) => {
    w.slept += s
    w.stopping = true
  }
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.slept, LOOK)
  assert.ok(w.said.includes('STOP file: the wait ends'))
})

test('the feature runner on an empty queue waits (never done); an item that comes later is built', async () => {
  const w = world({ items: ['', '', 'Late.'], sessions: [{ ...ready('l', 'Late.'), stop: true }] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.slice(0, 2), ['no features queued: waiting for one', 'start: Late.'])
  assert.equal(w.slept, 2 * IDLE_WAIT)
  assert.equal(w.idling, false)
})

test('the bug runner: an empty Bugs list waits for a bug, said once, then builds it', async () => {
  const w = world({ lane: 'bugs', items: ['', '', 'Bug.'], sessions: [{ ...ready('b'), stop: true }] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.slice(0, 2), ['no bugs queued: waiting for one', 'start: Bug.'])
  assert.equal(w.slept, 2 * IDLE_WAIT)
  assert.equal(w.idling, false)
  assert.match(w.tasks[0], / You are the BUG runner: your build folder is \.\.\/pr-watch-work\/bugs /)
})

test('a commit to ship first: said, and the first item builds on it', async () => {
  const w = world({ items: ['A.', ''], sessions: [ready('a')] })
  assert.equal(await buildLoop(w, 'first00aaa'), 'stopped')
  assert.deepEqual(w.steps.slice(0, 4), ['dev tree', 'ship first00aaa', 'groom Queue', 'base first00aaa'])
  assert.equal(w.said[0], 'shipping first00 first (the next item builds on it meanwhile)')
  assert.equal(w.said[1], 'start: A. (while the item before is tested)')
})

test('the build prompt: runner/prompt.md, then the runner note; the bug note when it holds', () => {
  const plain = buildPrompt('PROMPT\n\n', 'base1', DEV, 'tools', '', 'An item.')
  assert.equal(plain, "PROMPT\n\nRUNNER NOTE, overrides step 1's base: build on commit base1, not origin/main: `git -C " +
    '../pr-watch-work/dev checkout -B <branch> base1`. It holds the items before yours; one of them may still be tested and ' +
    'pushed meanwhile: do not wait for it and do not push. Read WORK.md and DECISIONS.md from ../pr-watch-work/dev after the ' +
    "checkout (this folder's may be one item behind).\n\nYour item: An item.")
  const both = buildPrompt('P', 'b', '/w/pr-watch-work/bugs', 'bugs', 'RULES', 'X.')
  assert.match(both, /`git -C \.\.\/pr-watch-work\/bugs checkout -B <branch> b`\. You are the BUG runner: /)
  assert.match(both, /one item behind\)\.\n\nTESTS, WORK\.md's Rules for building, word for word:\nRULES\n\nYour item: X\.$/)
})

test("the build prompt holds WORK.md's tests section verbatim, for the feature and the bug runner", () => {
  for (const lane of ['', 'bugs']) {
    const p = buildPrompt('P', 'b', DEV, lane, 'SECTION X', 'X.')
    assert.ok(p.includes(`${TESTS_HEAD}SECTION X\n\nYour item: X.`), lane)
    assert.doesNotMatch(p, /TEST FIRST|TESTS FOR A FEATURE/, lane)
  }
  const fix = buildPrompt('P', 'b', DEV, 'testfix', 'SECTION X', 'X.')
  assert.ok(fix.includes(TESTS_NOTE))
  assert.doesNotMatch(fix, /SECTION X/)
  assert.doesNotMatch(buildPrompt('P', 'b', DEV, '', '', 'X.'), /word for word/)   // no section: no TESTS part
})

test('a loop run pastes the section of the base commit into the build task', async () => {
  const w = world({ items: ['First.', ''], sessions: [ready('sha1', 'First.')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.ok(w.tasks[0].includes(`${TESTS_HEAD}RULES@main0`))
})

test('cut off by the usage limit: the next try builds on the same base', async () => {
  const w = world({ items: ['A.', 'A.', ''], sessions: [{ limited: true }, ready('a')], inbox: ['New.'] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.steps.filter((s) => s.startsWith('base')), ['base main0', 'base main0', 'base a', 'base main0'])
  assert.match(w.tasks[1], /build on commit main0, not origin\/main/)
})

test('a STOP while paused before the item: stopped, nothing built', async () => {
  const w = world({ items: ['A.'], inbox: ['New.'] })
  w.paused = () => true
  w.sleep = () => {                                  // pressed while it waits for Resume
    w.stopping = true
  }
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.ok(w.steps.includes('unstop'))
  assert.deepEqual(w.tasks, [])
})

test('the queue empty: it waits, the groom told of no new item', async () => {
  const empty = world({ items: [''] })
  assert.equal(await buildLoop(empty, ''), 'stopped')
  assert.deepEqual(empty.steps.slice(1, 2), ['groom Queue'])   // nothing added to look at
})

test('node failing midway: the item being shipped ends first, the error goes on', async () => {
  const w = world({ items: ['A.', 'B.'], sessions: [ready('a')], inbox: [] })
  let shipped = false
  w.ship = (sha) => {
    w.steps.push(`ship ${sha}`)
    return new Promise((done) => setTimeout(() => {
      shipped = true
      done('shipped')
    }, 20))
  }
  w.session = async () => {
    if (w.tasks.push('task') > 1) throw new Error('EISDIR')
    return ready('a')
  }
  await assert.rejects(buildLoop(w, ''), /EISDIR/)
  assert.equal(shipped, true)
})

test("before each build, what the build folder has uncommitted goes on a branch, said before the build's start",
  async () => {
  const branch = 'stopped/dev-20261009-233000'
  const w = world({ items: ['First.', 'Second.', ''], sessions: [ready('sha1'), ready('sha2')],
    left: [{ branch, ok: true }] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.kept, [`${DEV} dev · ${LEFT_BEFORE}`, `${DEV} dev · ${LEFT_BEFORE}`])
  assert.deepEqual(w.said.slice(0, 2), [`kept what dev had uncommitted: branch ${branch}`, 'start: First.'])
  assert.equal(w.said[2], 'start: Second. (while the item before is tested)')   // nothing left the second time
  const failed = world({ items: ['First.', ''], sessions: [ready('sha1')], left: [{ branch, ok: false }] })
  assert.equal(await buildLoop(failed, ''), 'stopped')                 // said; the build runs and its step 1 says more
  assert.deepEqual(failed.said.slice(0, 2), [`could not keep what dev had uncommitted (git -C ${DEV} status)`,
    'start: First.'])
})

test('an M item: a plan session first (the base to read at, the plan file), then the build with the plan in its prompt', async () => {
  const file = '/t/state/plans/runner-first.md'
  const w = world({ items: ['First.', ''], sessions: [{ result: `READY ${file}` }, ready('sha1', 'First.')] })
  w.size = 'M'
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.steps.slice(3, 6), ['session plan', 'session build', 'ship sha1'])
  assert.equal(w.tasks[0], planPrompt('PLANPROMPT\n', 'main0', DEV, '', file, '', 'First.'))
  assert.match(w.tasks[0], /git -C \.\.\/pr-watch-work\/dev checkout --detach main0.* Write the plan to \/t\/state\/plans\/runner-first\.md\./)
  assert.equal(w.tasks[1], buildPrompt('PROMPT\n', 'main0', DEV, '', 'RULES@main0', 'First.') +
    planNote('THE PLAN', 'FAILED <your item\'s title> · '))
  assert.deepEqual(w.opts.map((o) => o.size), ['M', 'M'])
  assert.deepEqual(w.opts[1].plans, ['a.txt'])                    // the plan's answer file, for the build's cost
})

test('the bug runner plans in its own folder, its plan file named for it; a plan that is wrong once is made again', async () => {
  const file = '/t/state/plans/bugs-first.md'
  const w = world({ lane: 'bugs', items: ['First.', ''], sessions: [{ result: `READY ${file}` },
    { result: 'FAILED First. · plan wrong: no such file' }, { result: `READY ${file}` }, ready('sha1', 'First.')] })
  w.size = 'M'
  assert.equal(await buildLoop(w, ''), 'stopped')                 // the bug runner waits for a bug: STOP ends it
  assert.deepEqual(w.steps.filter((s) => s.startsWith('session')), ['session plan', 'session build', 'session plan',
    'session build'])
  assert.match(w.tasks[0], /You are the BUG runner: your folder is \.\.\/pr-watch-work\/bugs/)
  assert.equal(w.tasks[2], planPrompt('PLANPROMPT\n', 'main0', DEV, 'bugs', file, 'no such file', 'First.'))
  assert.equal(w.kept.length, 2)                                  // the folder kept clean before the second round
})

test('a build that fails on a cheaper model gets one more on Opus, high; its READY ships; on Opus none', async () => {
  const w = world({ items: ['First.', ''], sessions: [{ result: 'FAILED First. · red', model: 'sonnet' },
    ready('sha1', 'First.')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.opts.map((o) => o.retry ?? false), [false, true])
  assert.deepEqual(w.steps.slice(3, 6), ['session build', 'session build', 'ship sha1'])
  assert.equal(w.kept.length, 2)                                  // a clean folder for the retry
  assert.ok(w.said.includes('  the build did not finish: one more, on Opus, high'))
  const opus = world({ items: ['First.'], sessions: [{ result: 'FAILED First. · red' }] })
  assert.equal(await buildLoop(opus, ''), 'stopping')             // as before: the runner stops
  assert.equal(opus.opts.length, 1)
  assert.ok(opus.said.includes('stopping: the build session did not finish'))
})

test('a base already on main gives way to main\'s head: the pass reads main\'s list', async () => {
  const w = world({ items: ['First.', 'Second.', ''], sessions: [ready('sha1'), ready('sha2')] })
  w.onMainShas = ['sha1']                            // sha1 shipped and main moved on
  w.head = 'main3'
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.match(w.tasks[1], /build on commit main3, not origin\/main/)
  assert.ok(w.steps.includes('base main3'))
})

test('a base not on main yet (its item still shipping) stays the next base', async () => {
  const w = world({ items: ['First.', 'Second.', ''], sessions: [ready('sha1'), ready('sha2')] })
  w.head = 'main3'
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.match(w.tasks[1], /build on commit sha1, not origin\/main/)
})

test('Antigravity on: the gate does not hold it, the item is built here by a build session', async () => {
  const w = Object.assign(world({ items: ['First.', ''], gates: [false], sessions: [ready('sha1')] }), { agy: true })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.ok(w.steps.includes('session build'))
  assert.ok(!w.said.some((l) => l.startsWith('paused by the usage gate')))
})

test('the groom after an add: a pass that applies one bug names it; one that adds nothing names none', async () => {
  const added = world({ lane: 'bugs', items: ['Bug.', ''], sessions: [ready('b1')], inbox: ['A new bug.\t01-bug.item'] })
  await buildLoop(added, '')
  const grooms = added.steps.filter((s) => s.startsWith('groom'))
  assert.equal(grooms[0], 'groom Bugs A new bug.')
  assert.ok(grooms.slice(1).every((s) => s === 'groom Bugs'))        // later passes added nothing
  const nothing = world({ lane: 'bugs', items: ['Bug.', ''], sessions: [ready('b1')] })
  await buildLoop(nothing, '')
  assert.ok(nothing.steps.every((s) => !s.startsWith('groom') || s === 'groom Bugs'))
})

test('a ticket session waits for the Mac: no item starts until it ends, said once; none waits: it starts at once', async () => {
  const w = world({ items: ['First.', ''], sessions: [ready('sha1', 'First.')] })
  w.macs = [[WAITS], [WAITS], []]
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.slice(0, 3), ['  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits', 'start: First.'])
  const free = world({ items: ['First.', ''], sessions: [ready('sha1', 'First.')] })
  assert.equal(await buildLoop(free, ''), 'stopped')
  assert.deepEqual(free.said, ['start: First.', 'no features queued: waiting for one', 'STOP file: the wait ends', 'stopped (STOP file)'])
  assert.equal(w.slept - free.slept, 2 * POLL)       // the two looks of the hold, nothing else
})

test("the tests runner's prompt runs one file, never the suite", () => {
  const p = buildPrompt('PROMPT\n', 'base1', '/w/pr-watch-work/testfix', 'testfix', 'RULES', 'x.a.A.test_b fails on v1.')
  assert.match(p, /`git -C \.\.\/pr-watch-work\/testfix checkout -B <branch> base1`\. You are the TESTS runner: /)
  assert.match(p, /first of the tests queue \(dev\/queue\/tests\/\)/)
  assert.match(p, /no `--changelog` in `run-queue\.sh ship-docs`/)
  assert.ok(p.includes("its `cargo nextest run -E '...'` from the item"))
  assert.ok(p.includes('`cargo nextest run -p <crate>`'))
  assert.match(p, /Never the whole workspace and never another crate/)
  assert.doesNotMatch(p, /full suite once a night/)
  assert.match(p, /\n\nYour item: x\.a\.A\.test_b fails on v1\.$/)
  assert.match(planPrompt('P', 'b', '/w/pr-watch-work/testfix', 'testfix', '/t/p.md', '', 'X.'),
    /You are the TESTS runner: your folder is \.\.\/pr-watch-work\/testfix .* never the workspace\. (?:A page test .* like any test\. )?Read WORK\.md/)
})

test('the tests runner: an empty queue waits for a test, then builds the one that came', async () => {
  const w = world({ lane: 'testfix', items: ['', 'A test.', ''], sessions: [{ ...ready('t1'), stop: true }],
    inbox: ['x.a.A.test_b fails on v1.\t01-bug.item'] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said,
    ['no tests queued: waiting for one', 'start: A test.', 'stopped (STOP file)'])
  assert.equal(w.slept, IDLE_WAIT)
  assert.match(w.tasks[0], / You are the TESTS runner: /)
})

test('the tests runner starts its item at once, whatever the load', async () => {
  const w = world({ lane: 'testfix', items: ['A test.'], sessions: [{ ...ready('t1'), stop: true }] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.slice(0, 1), ['start: A test.'])
  assert.equal(w.slept, 0)
})

test('the build prompts carry the no-page-test line', async () => {
  const { readFileSync } = await import('node:fs')
  for (const f of ['prompt-plan.md'])
    assert.match(readFileSync(new URL(`../../${f}`, import.meta.url), 'utf8'), /Write no page test/, f)
  const rules = testsSection(readFileSync(new URL('../../../../WORK.md', import.meta.url), 'utf8'))
  assert.match(buildPrompt('P', 'b', DEV, '', rules, 'X.'), /Write no page test/)
  assert.match(buildPrompt('P', 'b', DEV, 'testfix', '', 'X.'), /Write no page test/)
  assert.doesNotMatch(TESTS_NOTE, /do not fix one/)
})

test('a build that cannot check here parks the item with its words; no retry, the lane goes on', async () => {
  const w = world({ items: ['First.', 'Second.', ''], sessions: [{ result: 'FAILED First. · cannot check here: needs WebKit', model: 'sonnet' },
    ready('sha2', 'Second.')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.opts.map((o) => o.retry ?? false), [false, false])
  assert.ok(w.steps.includes('park -: needs WebKit'))
  assert.deepEqual(w.titles[0], 'First.')
  assert.ok(w.steps.includes('ship sha2'))
})

test('a build that finds its item already in the base: no retry, no stop, the lane goes on', async () => {
  const w = world({ items: ['First.', 'Second.', ''], sessions: [{ result: 'FAILED First. · already fixed at base abc1234, nothing left', model: 'sonnet' },
    ready('sha2', 'Second.')] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.opts.map((o) => o.retry ?? false), [false, false])
  assert.ok(w.steps.includes('ship sha2'))
})

const TESTED = (n, extra = '') => ({ title: `Item ${n}.`, text: `**Item ${n}.** *(S · bug)* ${extra}Alone: \`${aloneOf(`t::a::test_${n}`)}\`.` })

test('the tests runner: every item passes on main: no session, the item is dropped', async () => {
  const w = world({ lane: 'testfix', items: [['A test.', `Alone: \`${aloneOf('t::a::test_b')}\`.`], ''] })
  w.rechecks = [[]]
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.tasks, [])
  assert.ok(w.steps.includes('recheck main0 t::a::test_b'))
  assert.ok(w.steps.includes('drop A test.: passes on main main0: done, no session'))
  assert.ok(w.said.includes('  passes on main main0: done, no session (A test.)'))
})

test('the tests runner: three S items go to one plan and one build session, an item with no commit goes back to the top, to be built alone', async () => {
  const w = world({ lane: 'testfix', sessions: [{ result: 'READY /t/plan.md' }, { ...ready('sha1'), stop: true }] })
  w.rawWork = [TESTED(1), TESTED(2), TESTED(3)]
  w.commitSubjects = ['WORK.md: queued x', 'Item 1.', 'Item 3.']
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.match(w.tasks[0], /Plan these 3 items as one; name each item's cause with file:line/)
  assert.match(w.tasks[1], /Your items, in this order: 1\. Item 1\. \(still failing on main main0: t::a::test_1\) 2\. Item 2\./)
  assert.deepEqual(w.opts[0], { size: 'M' })
  assert.deepEqual(w.steps.filter((s) => /^(park|retry|ship)/.test(s)),
    ['retry Item 2.: its batch build made no commit for it', 'ship sha1'])
  assert.deepEqual(w.titles, ['Item 2.', 'Item 1.'])
})

test('a Retry alone item whose lone build does not finish parks, the lane goes on', async () => {
  const w = world({ lane: 'testfix', sessions: [{ result: 'FAILED x', model: 'opus' }] })
  w.rawWork = [TESTED(1, 'Retry alone: no commit. ')]
  const parkTo = w.park
  w.park = (...a) => (w.rawWork = [], w.stopping = true, parkTo(...a))   // the item leaves the queue
  assert.notEqual(await buildLoop(w, ''), 'stopping')
  assert.ok(w.steps.includes('park -: built alone too, its build did not finish: FAILED x'), w.steps.join('\n'))
  assert.ok(!w.said.includes('stopping: the build session did not finish'))
})

test('the refactor lane: a build that does not finish parks its item, the lane goes on', async () => {
  const w = world({ lane: 'refactor', items: [['Item.', 'body']], sessions: [{ result: 'FAILED x', model: 'opus' }] })
  const parkTo = w.park
  w.park = (...a) => (w.stopping = true, parkTo(...a))
  assert.notEqual(await buildLoop(w, ''), 'stopping')
  assert.ok(w.steps.includes('park -: the build did not finish: FAILED x'), w.steps.join('\n'))
  assert.ok(!w.said.includes('stopping: the build session did not finish'))
})

test('the tests runner: passes that drop items are no build tries: three in a row, then the item builds', async () => {
  const body = `Alone: \`${aloneOf('t::a::test_b')}\`.`
  const w = world({ lane: 'testfix', items: [['A.', body], ['A.', body], ['A.', body], ['A.', body]],
    sessions: [{ ...ready('t1'), stop: true }] })
  w.rechecks = [[], [], []]
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.steps.filter((s) => s.startsWith('drop ')).length, 3)
  assert.ok(w.steps.includes('session build'))
  assert.ok(!w.said.some((l) => l.startsWith('no progress')))
})

// The feature runner waits for the Bugs queue (the maintainer, 2026-10-26: "no release and new feature untill bug queue is empty")
test('Bugs queued: no item starts, one line, a look every 5 min; the board is told the count', async () => {
  const w = world({ items: ['First.', ''], sessions: [ready('sha1')] })
  w.bugCounts = [3, 3, 0]
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.filter((l) => /^(waits|goes on): .*bugs queued|^start/.test(l)), ['waits: 3 bugs queued', 'goes on: no bugs queued',
    'start: First.'])
  assert.deepEqual(w.marks, [3, 3, 0, 0, 0])
  assert.ok(w.slept >= 2 * IDLE_WAIT)
})

test('Bugs go from 2 to 0 during a wait: the runner goes on and says so', async () => {
  const w = world({ items: ['First.', ''], sessions: [ready('sha1')] })
  w.bugCounts = [2, 1, 0]
  await buildLoop(w, '')
  assert.deepEqual(w.said.filter((l) => /^(waits|goes on): .*bugs queued/.test(l)), ['waits: 2 bugs queued', 'goes on: no bugs queued'])
})

test('Bugs empty: the item starts, nothing said', async () => {
  const w = world({ items: ['First.', ''], sessions: [ready('sha1')] })
  await buildLoop(w, '')
  assert.ok(w.steps.includes('session build'))
  assert.equal(w.said.filter((l) => /^(waits|goes on): .*bugs queued/.test(l)).length, 0)
})

test('the bug runner ignores the Bugs queue', async () => {
  const w = world({ lane: 'bugs', items: ['Bug.', ''], sessions: [ready('b1')] })
  w.bugCounts = [5]
  await buildLoop(w, '')
  assert.ok(w.steps.includes('session build'))
  assert.equal(w.said.filter((l) => /^(waits|goes on): .*bugs queued/.test(l)).length, 0)
  assert.deepEqual(w.marks, [])
})

test('a ship held for Bugs keeps its item in the queue: built and shipped again once Bugs are gone', async () => {
  const w = world({ items: ['First.', 'First.', ''], sessions: [ready('sha1'), ready('sha1b')], ships: ['held', 'shipped'] })
  w.bugCounts = [0, 2, 0]
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.steps.filter((s) => s.startsWith('ship')), ['ship sha1', 'ship sha1b'])
  assert.deepEqual(w.said.filter((l) => /stopping/.test(l)), [])
})

test('an item built on a held one is kept too, not shipped over it', async () => {
  const w = world({ items: ['First.', 'Second.', ''], sessions: [ready('sha1'), ready('sha2')], ships: ['held'] })
  await buildLoop(w, '')
  assert.deepEqual(w.steps.filter((s) => s.startsWith('ship')), ['ship sha1'])
  assert.ok(w.said.some((l) => /sha2 kept, not shipped/.test(l)))
})

test('the last item held for Bugs is built again: the runner never says "queue empty: done" over it', async () => {
  const w = world({ items: ['First.', '', 'First.', ''], sessions: [ready('sha1'), ready('sha1b')], ships: ['held', 'shipped'] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.steps.filter((s) => s.startsWith('ship')), ['ship sha1', 'ship sha1b'])
})

test('an idle bug runner whose code changed asks for its restart and ends, said once', async () => {
  const w = world({ lane: 'bugs', items: ['', 'Never.'] })
  w.codes = ['a', 'b']
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said, ['no bugs queued: waiting for one', 'its code changed: it starts again on the new files'])
  assert.equal(w.restarts, 1)
  assert.equal(w.slept, IDLE_WAIT)
})

test('an idle bug runner whose code is the same naps on and asks for no restart', async () => {
  const w = world({ lane: 'bugs', items: ['', ''] })
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.restarts, 0)
  assert.equal(w.slept, 2 * IDLE_WAIT)
})

test('an idle bug runner that was stopped stays stopped when its code changed', async () => {
  const w = world({ lane: 'bugs', items: [''] })
  w.codes = ['a', 'b']
  w.sleep = () => {
    w.stopping = true                                // STOP came during the nap
  }
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.restarts, 0)
})

// VIP (the maintainer, 2026-10-27): marked items build first, in mark order, past the usage gate and the Bugs wait only
const mark = (title) => ({ item: title, title })
const vipsDone = (w) => w.steps.filter((s) => s === 'vip done').length

test('VIP, usage gate closed: three marks build in mark order, each ship past Bugs; the gate holds the next pass again', async () => {   // one gate look a pass: three VIP passes, then the one that waits
  const w = world({ items: ['First.', 'First.', 'First.', ''], gates: [false, false, false, false],
    sessions: [ready('sha1', 'C.'), ready('sha2', 'A.'), ready('sha3', 'B.')] })
  w.vips = [mark('C.'), mark('A.'), mark('B.')]
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.tasks.map((t) => t.match(/Your item: (.*)$/)[1]), ['C.', 'A.', 'B.'])
  assert.deepEqual(w.pasts, [true, true, true])
  const said = w.said.join('|')
  assert.ok(said.indexOf('start: B.') < said.indexOf('paused by the usage gate'))
  assert.equal(vipsDone(w), 3)
  assert.deepEqual(w.vips, [])
})

test('VIP, lane paused: your Pause holds the marks; no session starts and the mark stays', async () => {
  const w = world({ items: ['First.', 'Third.'], sessions: [ready('sha1', 'Second.')] })
  w.vips = [mark('Second.')]
  w.paused = () => true
  w.sleep = () => {                                  // the pause waits for Resume: Stop ends it
    w.stopping = true
  }
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.tasks.length, 0)
  assert.deepEqual(w.vips, [mark('Second.')])
})

test('VIP, its "pause here" line holds it: nothing starts and the mark stays', async () => {
  const w = world({ items: ['First.'], sessions: [ready('sha1', 'Second.')] })
  w.vips = [mark('Second.')]
  w.pauseHereAt = 'Second.'
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.equal(w.tasks.length, 0)
  assert.equal(w.vips.length, 1)
})

test('VIP, Bugs queued: the marked item builds; the next pass waits for Bugs as before', async () => {
  const w = world({ items: ['First.', ''], sessions: [ready('sha1', 'Second.')] })
  w.vips = [mark('Second.')]
  w.bugCounts = [3, 0]
  assert.equal(await buildLoop(w, ''), 'stopped')
  const said = w.said.join('|')
  assert.ok(said.indexOf('start: Second.') < said.indexOf('waits: 3 bugs queued'))
  assert.equal(w.said.filter((l) => l.startsWith('start')).length, 1)
})

test('VIP marked while the lane builds: it goes right after that build, before the next item', async () => {
  const w = world({ items: ['First.', 'Third.', ''], sessions: [ready('sha1'), ready('sha2', 'Second.')] })
  const build = w.session
  w.session = (...a) => {                            // marked while the first item builds
    if (!w.asked) {
      w.asked = true
      w.vips = [mark('Second.')]
    }
    return build(...a)
  }
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.said.filter((l) => l.startsWith('start')).map((l) => l.split(' (')[0]), ['start: First.', 'start: Second.'])
  assert.deepEqual(w.pasts, [false, true])
})

test('VIP built on an item that is held for Bugs: its commit is kept and its mark stays; it builds again', async () => {
  const w = world({ items: ['First.', 'First.', 'First.', ''], ships: ['held'],
    sessions: [ready('sha1'), ready('sha2', 'Second.'), ready('sha3', 'Second.')] })
  const build = w.session
  w.session = (...a) => {                            // marked while the first item builds
    if (!w.asked) {
      w.asked = true
      w.vips = [mark('Second.')]
    }
    return build(...a)
  }
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.tasks.map((t) => t.match(/Your item: (.*)$/)[1]).slice(1), ['Second.', 'Second.'])
  assert.equal(vipsDone(w), 1)                       // once, when the second build shipped
})

test('VIP: a build cut off by the usage limit keeps the mark; the same item builds again, then its mark is gone', async () => {
  const w = world({ items: ['First.', 'First.', ''], sessions: [{ limited: true, limitWait: { seconds: 60, again: 'at 12:00' } }, ready('sha1', 'Second.')] })
  w.vips = [mark('Second.')]
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.steps.filter((s) => s === 'vip done' || s.startsWith('session')), ['session build', 'session build', 'vip done'])
})

// The maintainer, 2026-11-01: a mark made during a Pause wait goes first when the pause clears
for (const marked of [true, false]) {
  test(`a Pause that clears picks again: ${marked ? 'the VIP marked during the wait goes first' : 'with no mark the first item starts'}`, async () => {
    const w = world({ items: ['First.', 'First.', ''], sessions: [ready('sha1', 'Second.'), ready('sha2', 'First.')] })
    let waited = false
    w.paused = () => !waited
    w.sleep = () => {
      waited = true
      if (marked) w.vips = [mark('Second.')]
    }
    await buildLoop(w, '')
    assert.equal(w.tasks[0].match(/Your item: (.*)$/)[1], marked ? 'Second.' : 'First.')
  })
}

test("a fold's build prompt says to run part-built for each part", () => {
  assert.match(foldNote(3), /run-queue\.sh part-built <N>/)
  assert.match(foldNote(3), /fold of 3 parts/)
  assert.equal(foldNote(1), '')
})

test("the Refactor note names the folders of the builder that reads it", () => {
  const first = buildPrompt('P', 'b', '/w/pr-watch-work/refactor', 'refactor', '', 'X.')
  assert.ok(first.includes('build folder is ../pr-watch-work/refactor wherever') && first.includes('fix folder is ../pr-watch-work/refactor-fix.'))
  const second = buildPrompt('P', 'b', '/w/pr-watch-work/refactor-2', 'refactor', '', 'X.')
  assert.ok(second.includes('build folder is ../pr-watch-work/refactor-2 wherever') && second.includes('fix folder is ../pr-watch-work/refactor-2-fix.'))
  assert.doesNotMatch(second, /pr-watch-work\/refactor(?!-2)/)
})

test('a parked item that shipped first leaves no base: the next item builds on main', async () => {
  const w = world({ items: ['B.', ''], sessions: [ready('b')], ships: ['parked'], gates: [false] })
  const end = await buildLoop(w, 'first0')
  assert.equal(end, 'stopped', w.said.join('|'))
  assert.deepEqual(w.steps.filter((s) => s.startsWith('base')), ['base main0', 'base b', 'base main0'])   // main's head, not 'base first0'
})

test('the feature, bug and Refactor runners build Rust the same way: each prompt has the cargo words', () => {
  for (const lane of ['', 'bugs', 'refactor']) {
    const p = buildPrompt('P', 'b', '/w/pr-watch-work/dev', lane, '', 'X.')
    assert.ok(p.includes(CARGO_NOTE), `lane '${lane}'`)
  }
  assert.ok(!buildPrompt('P', 'b', '/w/pr-watch-work/testfix', 'testfix', '', 'X.').includes(CARGO_NOTE))
})

// VIP past a shut usage gate (the maintainer, 2026-11-08): the VIP item builds; the first item that is not VIP stays
// held. After the VIP ships and its mark drops, the loop waits at the gate and starts nothing.
test('VIP, usage gate shut all through: the VIP item builds, then the item before it in line stays held at the gate', async () => {
  const w = world({ items: ['A.', 'A.', 'A.'], sessions: [ready('sha1', 'B.'), ready('shaA', 'A.')] })
  w.vips = [mark('B.')]
  w.gate = () => false                               // shut for the whole run
  w.sleep = () => {                                  // the pause between items is a sleep too; the gate wait's ends with Stop
    if (w.said.some((l) => l.startsWith('paused by the usage gate'))) w.stopping = true
  }
  assert.equal(await buildLoop(w, ''), 'stopped')
  assert.deepEqual(w.tasks.map((t) => t.match(/Your item: (.*)$/)[1]), ['B.'], 'only the VIP item builds')
  assert.equal(vipsDone(w), 1)
  assert.equal(w.said.filter((l) => l === 'VIP "B." builds past the shut usage gate').length, 1, 'it says so once, for the board to keep the pause')
  assert.ok(w.said.some((l) => l.startsWith('paused by the usage gate')), 'then the loop waits at the gate')
  assert.ok(!w.said.includes('start: A.'), 'A. never starts')
})
