// The errors loop (runner/ts/errorsloop.ts) on a made-up world: what a stopped loop took given back first, Stop ending
// it at its top, Pause or a red health check taking nothing, a batch said and triaged by one session whose task holds
// the records, READY settling the batch, a triage that did not finish giving it back, records that do not read, a nap
// between looks. The records themselves: errorwatch.test.mjs. Run by node's own test runner (devboard/check.sh
// runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { batchOf, errorsLook, errorsLoop, triagePrompt } from '../errorsloop.ts'
import { NAP } from '../waits.ts'

const TWO = JSON.stringify([{ id: 'e1', message: '  GitHub\n  said   no ' }, { id: 'e2', message: 'x'.repeat(100) }])

// A made-up world: the batches --take gives one after another (none left: '[]'), the triage's result line, Pause, the
// health check, Stop pressed after <stopAfter> naps; what it said, the calls to errorwatch, the sessions, the naps
function world({ batches = [TWO], result = 'READY triage', paused = false, red = null, stopped = false, stopAfter = 1, told = [] } = {}) {
  const w = {
    t: '/t', repo: '/r', said: [], calls: [], sessions: [], naps: [],
    stopped: () => stopped,
    paused: () => paused,
    red: () => red,
    macWaits: () => [],
    take: () => (w.calls.push('take'), batches.shift() ?? '[]'),
    untake: (ids) => w.calls.push(['untake', ...ids].join(' ')),
    settle: (ids) => (w.calls.push(['settle', ...ids].join(' ')), '1 bug queued, 1 network'),
    lines: (ids) => (w.calls.push(['lines', ...ids].join(' ')), told),   // errorwatch --lines: the dev chat's lines
    tell: (line) => w.calls.push('tell ' + line),
    session: async (task, label) => {
      w.sessions.push({ task, label })
      return { result, answer: '/t/sessions/x-triage.txt', limited: false, offline: false }
    },
    say: (line) => w.said.push(line),
    nap: (s) => {
      w.naps.push(s)
      if (w.naps.length >= stopAfter) stopped = true
    },
  }
  return w
}

test('a batch is said, triaged by one session with the records under its task, and settled after READY', async () => {
  const w = world()
  assert.equal(await errorsLook(w), true)
  assert.deepEqual(w.said, [`2 new: GitHub said no; ${'x'.repeat(90)}`, '1 bug queued, 1 network'])
  assert.deepEqual(w.calls, ['take', 'settle e1 e2', 'lines e1 e2'])
  assert.equal(w.sessions.length, 1)
  assert.equal(w.sessions[0].label, 'triage')
  assert.equal(w.sessions[0].task, triagePrompt('/t', '/r', TWO))
  assert.ok(w.sessions[0].task.endsWith(`\n\nThe records (JSON):\n${TWO}`))
})

test("the triage's task names the runner's folders and asks for one last line", () => {
  const task = triagePrompt('/t', '/r', '[]')
  assert.match(task, /\/t\/queue\/bugs\/\*\.json, \/t\/queue\/parked\/bugs\/\*\.json and \/t\/queue\/items\/\*\.md/)
  assert.match(task, /log --grep .\^done: <its title>/)
  assert.match(task, /run \/t\/run-queue\.sh queue-add --force --lane bugs error-<id> \/t\/sessions\/error-<id>\.item/)
  assert.match(task, /Record each with \/t\/run-queue\.sh errorwatch --outcome <id> <kind> "<text>"/)
  assert.match(task, /End with exactly one last line: READY triage, or FAILED triage · <why>\.\n/)
})

test("the triage's task looks for a fix that shipped already, and queues one that came back through --back", () => {
  const task = triagePrompt('/t', '/r', '[]')
  assert.match(task, /git -C \/r show origin\/main:CHANGELOG\.md: each "### <title>" under its "## vX\.Y\.Z"/)
  assert.match(task, /its commit \(the one that added its note: git -C \/r log origin\/main --format=%H -1 -S "### <its title>" -- CHANGELOG\.md\)/)
  assert.match(task, /run \/t\/run-queue\.sh errorwatch --back <id> \/t\/sessions\/error-<id>\.item <its vX\.Y\.Z> <its commit> "<its title>"/)
  assert.match(task, /when it says "not back" \(the record is from before the fix\), nothing is queued: record kind already or known/)
})

test('a triage that did not finish gives the batch back, with its result line or none', async () => {
  for (const [result, why] of [['FAILED triage · no network', 'FAILED triage · no network'], ['', 'no result line']]) {
    const w = world({ result })
    await errorsLook(w)
    assert.deepEqual(w.calls, ['take', 'untake e1 e2'])
    assert.equal(w.said.at(-1), `the triage did not finish (${why}): again in the next batch`)
  }
})

test('paused, or the health check red: nothing is taken and no session starts', async () => {
  for (const w of [world({ paused: true }), world({ red: 'red: GitHub' })]) {
    assert.equal(await errorsLook(w), true)
    assert.deepEqual([w.calls, w.sessions, w.said], [[], [], []])
  }
})

test('no new records, or records that do not read: no session, nothing said', async () => {
  for (const found of ['[]', '', 'not json', '{"id": "e1"}', '[{"message": "no id"}, {"id": ""}]']) {
    const w = world({ batches: [found] })
    await errorsLook(w)
    assert.deepEqual([w.calls, w.sessions, w.said], [['take'], [], []], found)
  }
})

test('the records read: their ids, their messages with the spaces made one, none for a record with no message', () => {
  assert.deepEqual(batchOf('[{"id": "a", "message": " one\\ttwo "}, {"id": "b"}, {"id": 3}]'), { ids: ['a', 'b'], said: 'one two; ' })
})

test('Stop ends the loop at its top; first what a stopped loop took is given back', async () => {
  const w = world({ stopped: true })
  await errorsLoop(w)
  assert.deepEqual(w.calls, ['untake'])
  assert.deepEqual(w.said, ['stopped by you'])
  assert.deepEqual(w.naps, [])
})

test('the loop naps 2 min between looks until Stop', async () => {
  const w = world({ batches: [TWO, '[]'], stopAfter: 2 })
  await errorsLoop(w)
  assert.deepEqual(w.naps, [NAP, NAP])
  assert.equal(NAP, 120)
  assert.deepEqual(w.calls, ['untake', 'take', 'settle e1 e2', 'lines e1 e2', 'take'])
  assert.equal(w.said.at(-1), 'stopped by you')
})

test('triagePrompt sends a tools-lane record to queue-add --lane tools', () => {
  const task = triagePrompt('/t', '/r', '[]')
  assert.match(task, /"lane": "tools"/)
  assert.match(task, /\/t\/queue\/tools\/\*\.json, \/t\/queue\/parked\/tools\/\*\.json, \/t\/queue\/items\/\*\.md/)
  assert.match(task, /run \/t\/run-queue\.sh queue-add --force --lane tools error-<id> \/t\/sessions\/error-<id>\.item/)
})

test('triagePrompt sends an app defect to the Refactor lane and looks in the .json files', () => {
  const task = triagePrompt('/t', '/r', '[]')
  assert.match(task, /run \/t\/run-queue\.sh queue-add --force --lane bugs error-<id> /)
  assert.match(task, /\/t\/queue\/bugs\/\*\.json, \/t\/queue\/parked\/bugs\/\*\.json and \/t\/queue\/items\/\*\.md/)
  assert.doesNotMatch(task, /\*\.item, |pr-watch-ctl/)
})

test('after READY each line of --lines is told once; after FAILED none', async () => {
  const w = world({ told: ['Error: A: x. Queued: tools bug "T".', 'Error: B: y. Network drop, nothing queued.'] })
  await errorsLook(w)
  assert.deepEqual(w.calls.slice(2), ['lines e1 e2', 'tell Error: A: x. Queued: tools bug "T".', 'tell Error: B: y. Network drop, nothing queued.'])
  const failed = world({ result: 'FAILED triage · x', told: ['never'] })
  await errorsLook(failed)
  assert.deepEqual(failed.calls, ['take', 'untake e1 e2'])
})
