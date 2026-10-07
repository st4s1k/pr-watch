// The watchdog (runner/ts/watchdog.ts) on a made-up world: the runner's last stop line, not the watchdog's, an error
// record's, a groomed title or the tools runner's; a stop of its own gets one doctor, then the runner starts again
// (first the commit the doctor names); the maintainer's stop or an empty queue ends the watch; the usage limit is no
// try; a 4th doctor in 12 h is left for the maintainer; Stop ends it; the tools runner gone with no word starts again
// once, one that stopped with a reason is left. The bash side: devboard/tests/test_restart.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { doctorPrompt, lastStop, toolsWatch, watch } from '../watchdog.ts'
import { controlWorld } from './controlkit.mjs'

const NOW = 1_800_000_000
const line = (i, words) => `2026-10-07 01:${String(i).padStart(2, '0')} ${words}`

// The switches' made-up world with the watchdog's own: queue.log's <lines>, the doctors' <results> one a session
// ({ result, limited }), Stop pressed at the given look
function watchWorld({ lines = [], results = [], stopAt = 0, ...opts } = {}) {
  const w = controlWorld(opts)
  return Object.assign(w, {
    lines: () => w.logLines,
    logLines: lines,
    looks: 0, tasks: [], ran: [], napped: [],
    stopped: () => stopAt > 0 && w.looks >= stopAt,
    seconds: () => NOW,
    sleep: (s) => {
      w.slept.push(s)
      w.looks++
    },
    nap: (s) => w.napped.push(s),
    session: async (task, label) => {
      w.tasks.push(label)
      const end = results.shift() ?? { result: '' }
      return { result: end.result ?? '', answer: '/a', limited: end.limited ?? false, offline: false }
    },
    runQueue: (args) => w.ran.push(args.join(' ')),
  })
}

test("the runner's last stop line: never the watchdog's, an error record's, a groomed title or the tools runner's", () => {
  const lines = [line(0, 'stopping: the build session did not finish'), line(1, '[tools] stopping: x'),
    line(2, 'watchdog: the runner stopped (x)'), line(3, 'errors: stopping x'), line(4, '  groomed: "a stopping thing"'),
    line(5, '  a sub-line, stopping')]
  assert.deepEqual(lastStop(lines), { n: 1, line: lines[0] })
  assert.equal(lastStop([line(0, 'start: x')]), null)
})

test('a stop of its own gets one doctor; READY with a commit starts the runner again with it first', async () => {
  const stop = line(9, 'stopping: the build session did not finish')
  const w = watchWorld({ lines: [], results: [{ result: 'READY 1234567890abc doctor · rebased' }, { result: 'READY - doctor · ok' }],
    stopAt: 4 })
  const look = w.sleep
  w.sleep = (s) => {                                // the runner stops after the first look, then again after the second
    look(s)
    if (w.looks === 1) w.logLines = [stop]
    if (w.looks === 2) w.logLines = [stop, line(10, 'start: x'), line(11, 'stopping: again')]
  }
  assert.equal(await watch(w), 0)
  assert.deepEqual(w.tasks, ['doctor', 'doctor'])
  assert.deepEqual(w.ran, ['start 1234567890abc', 'start'])
  assert.deepEqual(w.said, ['watchdog: the runner stopped (stopping: the build session did not finish): a doctor session settles it',
    'watchdog: starting the runner again, 1234567 first', 'watchdog: the runner stopped (stopping: again): a doctor session settles it',
    'watchdog: starting the runner again'])
  assert.equal(w.read('.watchdog-tries'), `${NOW}\n${NOW}\n`)
})

test('a stop seen before it started is not its own; the maintainer\'s stop or an empty queue ends the watch', async () => {
  const before = watchWorld({ lines: [line(0, 'stopping: x')], stopAt: 2 })
  assert.equal(await watch(before), 0)
  assert.deepEqual([before.tasks, before.read('.watchdog-seen')], [[], '1\n'])
  const done = watchWorld()
  done.sleep = () => {
    done.logLines = [line(0, 'the queue is empty: nothing to build')]
  }
  assert.equal(await watch(done), 0)
  assert.deepEqual(done.tasks, [])
})

test('the usage limit stopping the doctor is no try: the same stop again in 30 min', async () => {
  const w = watchWorld({ results: [{ limited: true }, { result: 'FAILED doctor · cannot' }] })
  w.sleep = () => {
    w.logLines = [line(0, 'stopping: x')]
  }
  assert.equal(await watch(w), 1)                   // the second doctor failed: left for the maintainer
  assert.deepEqual(w.napped, [1800])
  assert.deepEqual(w.said.filter((s) => !s.includes('settles it')), ['watchdog: the usage limit stopped the doctor: again in 30 min',
    'watchdog: left for the maintainer: FAILED doctor · cannot'])
  assert.equal(w.read('.watchdog-tries'), `${NOW}\n`)
})

test('a step run by hand (a push, a ship, a fix, a park) holds the doctor back until it ends', async () => {
  const w = watchWorld({ results: [{ result: 'READY - doctor · ok' }], stopAt: 4 })
  const look = w.sleep
  w.sleep = (s) => {
    look(s)
    w.logLines = [line(0, 'stopping: x')]
  }
  w.running = (pattern) => {
    assert.equal(pattern, 'run-queue.sh (push|ship|fix|park)')
    return w.looks < 3                              // the hand step ends after two looks
  }
  assert.equal(await watch(w), 0)
  assert.deepEqual(w.tasks, ['doctor'])
  assert.equal(w.said.length, 2)
})

test('a 4th doctor in 12 h is left for the maintainer; Stop ends the watch and starts nothing', async () => {
  const w = watchWorld({ files: { '.watchdog-tries': `${NOW - 60}\n${NOW - 30}\n${NOW - 10}\n${NOW - 50000}\n` } })
  w.sleep = () => {
    w.logLines = [line(0, 'stopping: x')]
  }
  assert.equal(await watch(w), 1)
  assert.deepEqual(w.said, ['watchdog: 3 doctor sessions in 12 h: left for the maintainer'])
  const stopped = watchWorld({ files: { STOPPED: '' }, stopAt: 1, lines: [] })
  stopped.sleep = () => {
    stopped.looks++
    stopped.logLines = [line(0, 'stopping: x')]
  }
  assert.equal(await watch(stopped), 0)
  assert.deepEqual([stopped.tasks, stopped.ran], [[], []])
})

test('the tools runner gone with no word starts again once; one that stopped with a reason is left', () => {
  const w = watchWorld({ lines: [line(0, '[tools] start: First item.'), line(1, '  build session: READY x')] })
  toolsWatch(w)
  toolsWatch(w)                                     // the same last line: seen
  assert.deepEqual(w.ran, ['start-tools'])
  assert.deepEqual(w.said, ['watchdog: the tools runner stopped with no word of its own (last: start: First item.): starting it again'])
  for (const last of ['stopped (STOP-tools file)', 'stopping: no worktree', 'no progress on "x" twice: stopping']) {
    w.logLines = [line(2, `[tools] ${last}`)]
    toolsWatch(w)
  }
  w.logLines = [line(3, '[tools] start: y')]
  w.tmux.add('pr-watch-tools-runner')
  toolsWatch(w)                                     // it runs
  w.tmux.clear()
  w.files.set('.restart-pr-watch-tools-runner', '')
  toolsWatch(w)                                     // a restart starts it
  assert.deepEqual(w.ran, ['start-tools'])
})

test('a 4th stop of the tools runner in 12 h is left for the maintainer', () => {
  const w = watchWorld({ lines: [line(0, '[tools] start: x')], files: { '.watchdog-tools-tries': `${NOW - 60}\n${NOW - 30}\n${NOW - 10}\n` } })
  toolsWatch(w)
  assert.deepEqual([w.ran, w.said], [[], ['watchdog: the tools runner stopped a 4th time in 12 h: left for the maintainer']])
})

test("the doctor's task names the stop, the log's end, the runner's code and the one last line", () => {
  const task = doctorPrompt('/t', '/t/state/queue.log', 'stopping: x', ['a', 'b'])
  assert.ok(task.startsWith('The pr-watch queue runner stopped. Its last word in /t/state/queue.log: "stopping: x". ' +
    "The log's last 40 lines:\na\nb\n\nYou are a fresh pr-watch session"))
  assert.ok(task.includes('Read /t/README.md, /t/run-queue.sh (its commands run in node: /t/runner/ts/)'))
  assert.ok(task.endsWith('or FAILED doctor · <why, for the maintainer>.'))
})
