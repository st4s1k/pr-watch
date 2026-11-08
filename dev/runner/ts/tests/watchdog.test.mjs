// The watchdog (runner/ts/watchdog.ts, doctor.ts) on a made-up world: every lane's trouble gets one doctor, at most 3
// in 12 h a lane. A stop of its own (the feature runner's, the bug runner's: never one for the other), then the runner
// starts again (first the commit the doctor names); the maintainer's stop or an empty queue is no trouble; a failed
// release, fixed and cut again in its lane; a Check stuck at 4 h, its hung process ended by the doctor, else the lane
// restarted with its build shipped first (its STOP file kept), one doctor only though ps's time moves; a 4th in 12 h
// left for the maintainer; a build whose session's steps go on is no hang, its steps stopped it is; a suite the Mac
// slept through is no hang (the Mac's sleep noted at each look, in state/.mac-sleep; a failed reading keeps the notes;
// its dark wake counted as sleep), one that hangs after a night asleep is stuck for its time awake; the usage limit
// is no try; a step by hand holds the doctor back; a lane gone with no word
// starts again (never one turned off, nor one the maintainer stopped, whatever came after); its code changing starts
// the watchdog again; Stop ends it; a runner paused by you (its own Pause or the header's) gets no doctor until
// Resume. What a lane's trouble is: trouble.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { HAND } from '../../../devboard/hooks/reader/watchlanes.ts'
import { holdsOf } from '../control.ts'
import { doctorPrompt } from '../doctor.ts'
import { lookOnce, watch } from '../watchdog.ts'
import { WAITS } from './mackit.mjs'
import { ago, NOW, proc, step, watchWorld } from './watchkit.mjs'

const NICE = 'nice -n 10 caffeinate -i'

// The watch, its world changed at its first look by <then> (the lines, the processes); Stop at the look given
async function watching(w, then) {
  const look = w.sleep
  w.sleep = (s) => {
    look(s)
    if (w.looks === 1) then(w)
  }
  return watch(w)
}

test('a stop of its own gets one doctor; READY with a commit starts the runner again with it first', async () => {
  const w = watchWorld({ results: [{ result: 'READY 1234567890abc doctor · rebased it onto main' }], stopAt: 3 })
  assert.equal(await watching(w, () => {
    w.logLines = [ago(1, 'stopping: the build session did not finish')]
  }), 0)
  assert.deepEqual(w.tasks, ['doctor'])
  assert.deepEqual(w.started, [`pr-watch-queue FIRST=1234567890abc ${NICE} /t/run-queue.sh loop`])
  assert.deepEqual(w.said, ['watchdog: the runner stopped (stopping: the build session did not finish): a doctor session is on it',
    'watchdog: the runner stopped (stopping: the build session did not finish): rebased it onto main; started again, 1234567 first'])
  assert.equal(w.laneMark('runner', 'tries'), `${NOW}\n`)
})

test("the bug runner's stop gets its own doctor, never the feature runner's; the maintainer's stop is no trouble", async () => {
  const w = watchWorld({ results: [{ result: 'READY - doctor · settled' }], stopAt: 3 })
  await watching(w, () => {
    w.logLines = [ago(3, 'stopped (STOP file)'), ago(2, 'the queue is empty: nothing to build'), ago(1, '[bugs] stopping: x')]
  })
  assert.deepEqual(w.tasks, ['doctor'])
  assert.deepEqual(w.said, ['watchdog: the bug runner stopped (stopping: x): a doctor session is on it',
    'watchdog: the bug runner stopped (stopping: x): settled; started again'])
  assert.deepEqual(w.started, [`pr-watch-bugs LANE=bugs FIRST= ${NICE} /t/run-queue.sh loop`])
  assert.equal(w.laneMark('bugs', 'tries'), `${NOW}\n`)
})

test("a runner paused by you gets no doctor until Resume, the others still do; the header's Pause holds every runner", async () => {
  const w = watchWorld({ results: [{ result: 'READY - doctor · settled' }, { result: 'READY - doctor · settled' }],
    lines: [ago(2, 'stopping: x'), ago(1, '[bugs] stopping: y')], files: { 'PAUSED-queue': '2026-10-09T21:04:00\n' } })
  assert.equal(await lookOnce(w), true)
  assert.equal(await lookOnce(w), false)            // the bug runner's stop settled; the runner's waits for Resume
  assert.deepEqual([w.tasks, w.started], [['doctor'], [`pr-watch-bugs LANE=bugs FIRST= ${NICE} /t/run-queue.sh loop`]])
  w.remove('PAUSED-queue')                          // Resume: its stop gets its doctor now
  assert.equal(await lookOnce(w), true)
  assert.deepEqual(w.tasks, ['doctor', 'doctor'])
  const all = watchWorld({ results: [{ result: 'READY - doctor · settled' }], files: { PAUSED: '' },
    lines: [ago(3, 'stopping: x'), ago(2, '[bugs] stopping: y'), ago(1, '[tools] stopping: z')] })
  assert.equal(await lookOnce(all), false)
  assert.deepEqual(all.tasks, [])
})

test('the tests job paused by you is left alone, gone too; under the header\'s Pause it is still watched', async () => {
  const up = { '.watchdog-up': 'pr-watch-tests\n' }
  const own = watchWorld({ tests: false, files: { ...up, 'PAUSED-tests': '2026-10-15T03:18:00\n' } })
  assert.equal(await lookOnce(own), false)
  assert.deepEqual(own.started, [])
  const all = watchWorld({ tests: false, files: { ...up, PAUSED: '' } })   // its suite finishes: a hang there still gets a doctor
  await lookOnce(all)
  assert.deepEqual(all.started, [`pr-watch-tests ${NICE} /t/run-queue.sh tests`])
})

test('a stop before it started is settled by whoever started it', async () => {
  const w = watchWorld({ lines: [ago(5, 'stopping: x')], stopAt: 2 })
  assert.equal(await watch(w), 0)
  assert.deepEqual([w.tasks, w.laneMark('runner', 'seen')], [[], `${w.lines()[0]}\n`])
})

test('a handled trouble is remembered by its line: the same log split another way finds it once', async () => {
  const failed = ago(5, '  release v1.80.0 failed (see x)')
  const w = watchWorld({ lines: [ago(6, '  pushed abc1234 to main'), failed], stopAt: 4, marks: { runner: { seen: `${failed}\n` } } })
  await watching(w, () => {
    w.logLines = [ago(9, 'a'), ago(8, 'b'), ago(7, 'c'), ago(6, '  pushed abc1234 to main'), failed, ago(1, 'next item')]
  })
  assert.deepEqual([w.tasks, w.started], [[], []])
  const old = watchWorld({ lines: [ago(6, 'x'), failed], stopAt: 2, marks: { runner: { seen: '2\n' } } })   // an older count
  await watch(old)
  assert.deepEqual([old.tasks, old.laneMark('runner', 'seen')], [[], `${failed}\n`])
})

test('a failed release gets a doctor and is cut again, in its own lane and its own tmux session', async () => {
  const w = watchWorld({ results: [{ result: "READY - doctor · bin/release.sh's tag step fixed" },
    { result: 'READY - doctor · the network was down' }], stopAt: 4, alive: ['pr-watch-queue', 'pr-watch-bugs'] })
  await watching(w, () => {
    w.logLines = [ago(2, '  pushed abc1234 to main'), ago(1, '  release v1.80.0 failed (see /t/sessions/release-v1.80.0.log)'),
      ago(1, '[bugs]   release v1.80.1 failed (see x)')]
  })
  assert.deepEqual(w.tasks, ['doctor', 'doctor'])
  assert.deepEqual(w.started, ['pr-watch-release-again LANE= /t/run-queue.sh release'])   // the second waits for the first
  assert.ok(w.prompts[0].includes("the runner's release v1.80.0 failed"))
  assert.deepEqual(w.said.filter((l) => !l.includes('is on it')), [
    "watchdog: the runner release v1.80.0 failed: bin/release.sh's tag step fixed; cut again",
    'watchdog: the bug runner release v1.80.1 failed: the network was down; a cut runs already'])
  const bugs = watchWorld({ results: [{ result: 'READY - doctor · ok' }], alive: ['pr-watch-bugs'],
    lines: [ago(1, '[bugs]   release v1.80.1 failed (see x)')] })
  await lookOnce(bugs)
  assert.deepEqual(bugs.started, ['pr-watch-release-again LANE=bugs /t/run-queue.sh release'])
})

test("a release doctor's commit is pushed (and so released) before any new cut", async () => {
  const w = watchWorld({ results: [{ result: 'READY 69faa9160000000000000000000000000000abcd doctor · picture fixed' }],
    alive: ['pr-watch-queue'], lines: [ago(1, '  release v1.80.0 failed (see x)')] })
  await lookOnce(w)
  assert.deepEqual(w.started, ['pr-watch-release-again LANE= /t/run-queue.sh push 69faa9160000000000000000000000000000abcd'])
  assert.ok(w.said.includes("watchdog: the runner release v1.80.0 failed: picture fixed; the doctor's 69faa91 pushed, cut again"))
})

// The bug runner shipping 3cf1224 since 4 h, its parse check silent: its ship's node under its tmux pane
const HUNG = {
  alive: ['pr-watch-bugs'],
  panes: { 'pr-watch-bugs': ['100'] },
  procs: [proc('100', '1', 600, 'bash /t/run-queue.sh loop'), proc('101', '100', 600, 'node /t/runner/ts/cli.mjs loop'),
    proc('102', '101', 240, 'node --no-warnings /t/runner/ts/cli.mjs ship 3cf1224abcdef /x/answer Fix x')],
  lines: [ago(600, '[bugs] start: Old bug.'), ago(590, '[bugs]   build session: READY d0828dd1 Old bug.'),
    ago(590, '[bugs]   d0828dd parses (the tests job tests its release)'), ago(589, '[bugs]   pushed d0828dd to main'),
    ago(585, '[bugs]   released v1.80.0'), ago(250, '[bugs] start: Fix x.'),
    ago(241, '[bugs]   build session: READY 3cf1224abcdef Fix x.')],
}

test('a Check at 4 h is stuck: one doctor ends its hung process', async () => {
  const w = watchWorld({ ...HUNG, results: [(world) => {
    world.procs = world.procs.filter((p) => p.pid !== '102')
    return { result: 'READY - doctor · ended the hung parse check (pid 102); the bug runner ships it again' }
  }] })
  assert.equal(await lookOnce(w), true)
  assert.deepEqual(w.tasks, ['doctor'])
  assert.ok(w.prompts[0].includes("the bug runner's Check is stuck: it runs 4 h awake (usually under 1 min)"))
  assert.ok(w.prompts[0].includes('102 · 240 min · node --no-warnings /t/runner/ts/cli.mjs ship 3cf1224abcdef'))
  assert.deepEqual(w.said, ['watchdog: the bug runner Check stuck 4 h (usually under 1 min): a doctor session is on it',
    'watchdog: the bug runner Check unstuck (it ran 4 h): ended the hung parse check (pid 102); the bug runner ships it again'])
  assert.deepEqual(w.killed, [])
})

test('a Check past its time while a ticket session waits for the Mac: no doctor, a hold is no hang; it is stuck again after', async () => {
  const w = watchWorld({ ...HUNG, macs: [[WAITS]] })
  assert.equal(await lookOnce(w), false)
  assert.deepEqual([w.tasks, w.said], [[], []])
  const after = watchWorld({ ...HUNG, macs: [[]] })
  assert.equal(await lookOnce(after), true)
  assert.deepEqual(after.tasks, ['doctor'])
})

// ps says how long the ship runs a second more at each look
const later = (world) => {
  world.procs = world.procs.map((p) => (p.pid === '102' ? { ...p, secs: p.secs + 1 } : p))
}

test('still stuck after its doctor: the lane restarts, its build shipped first, its STOP file kept; one doctor only',
  async () => {
    const w = watchWorld({ ...HUNG, files: { 'STOP-bugs': '' }, results: [(world) => {
      later(world)
      return { result: 'READY - doctor · found nothing to end' }
    }] })
    await lookOnce(w)
    assert.deepEqual(w.killed, ['pr-watch-bugs'])
    assert.deepEqual(w.started, [`pr-watch-bugs LANE=bugs FIRST=3cf1224abcdef ${NICE} /t/run-queue.sh loop`])
    assert.ok('bugs' in holdsOf(w).holds.stopped)   // the maintainer asked it to stop after its item: it still does
    assert.equal(w.said.at(-1), 'watchdog: the bug runner Check unstuck (it ran 4 h): found nothing to end; the bug runner restarted')
    later(w)
    await lookOnce(w)
    assert.deepEqual(w.tasks, ['doctor'])
  })

test('a doctor saying not stuck, ending nothing, leaves the lane running though it still reads stuck', async () => {
  const w = watchWorld({ ...HUNG, results: [(world) => {
    later(world)
    return { result: 'READY - doctor · the build is not stuck; it started a minute ago' }
  }] })
  await lookOnce(w)
  assert.deepEqual([w.killed, w.started], [[], []])
})

test('a fourth hang in 12 h is left for the maintainer, said once', async () => {
  const w = watchWorld({ ...HUNG, marks: { bugs: { tries: `${NOW - 60}\n${NOW - 30}\n${NOW - 10}\n${NOW - 50000}\n` } } })
  await lookOnce(w)
  await lookOnce(w)
  assert.deepEqual(w.tasks, [])
  assert.deepEqual(w.said, ['watchdog: the bug runner Check stuck 4 h (usually under 1 min): left for the maintainer ' +
    '(the 4th in 12 h)'])
})

test('a Release within its usual time is not stuck', async () => {
  const w = watchWorld({ ...HUNG, procs: [...HUNG.procs.slice(0, 2), proc('102', '101', 5, 'node /t/runner/ts/cli.mjs ship 3cf1224abcdef')],
    lines: [...HUNG.lines, ago(4, '[bugs]   3cf1224 parses'), ago(2, '[bugs]   pushed 3cf1224 to main')] })
  assert.equal(await lookOnce(w), false)
  assert.deepEqual([w.tasks, w.said], [[], []])
})

test('the usage limit stopping the doctor is no try: the same stop again once the limit resets', async () => {
  const resets = { limited: true, limitWait: { seconds: 1500, again: 'again at 20:51 (the limit resets 20:50)' } }
  const w = watchWorld({ results: [resets, { result: 'FAILED doctor · cannot' }], stopAt: 4 })
  await watching(w, () => {
    w.logLines = [ago(1, 'stopping: x')]
  })
  assert.deepEqual(w.napped, [1500])
  assert.deepEqual(w.tasks, ['doctor', 'doctor'])
  assert.deepEqual(w.said.filter((s) => !s.includes('is on it')), ['watchdog: the runner stopped (stopping: x): the usage limit ' +
    'stopped the doctor: again at 20:51 (the limit resets 20:50)',
    'watchdog: the runner stopped (stopping: x): left for the maintainer (FAILED doctor · cannot)'])
  assert.equal(w.laneMark('runner', 'tries'), `${NOW}\n`)
})

test('the login failing stops the doctor: no try, no \'left for the maintainer\', the same stop again', async () => {
  const w = watchWorld({ results: [{ login: true }, { result: 'FAILED doctor · cannot' }], stopAt: 4 })
  await watching(w, () => {
    w.logLines = [ago(1, 'stopping: x')]
  })
  assert.deepEqual(w.tasks, ['doctor', 'doctor'])
  assert.deepEqual(w.said.filter((s) => !s.includes('is on it')), ['watchdog: the runner stopped (stopping: x): the login failed ' +
    'in the doctor: again once it works',
    'watchdog: the runner stopped (stopping: x): left for the maintainer (FAILED doctor · cannot)'])
  assert.equal(w.laneMark('runner', 'tries'), `${NOW}\n`)                // the first try was given back
})

test('a lane that stopped while the login fails gets no doctor: it starts again and waits for the login', async () => {
  const w = watchWorld({ files: { 'login-failed': '17:32\n1000\n' }, stopAt: 3 })
  await watching(w, () => {
    w.logLines = [ago(1, 'stopping: the build session did not finish')]
  })
  assert.deepEqual(w.tasks, [])
  assert.deepEqual(w.started, [`pr-watch-queue FIRST= ${NICE} /t/run-queue.sh loop`])
  assert.deepEqual(w.said, ['watchdog: the runner stopped (stopping: the build session did not finish): the login fails, no ' +
    'doctor; started again, it waits for the login'])
  assert.equal(w.laneMark('runner', 'tries'), '')
})

test('a limit that resets more than 30 min away: the doctor again in 30 min, the watchdog looking meanwhile', async () => {
  const far = { limited: true, limitWait: { seconds: 3 * 3600, again: 'again at 23:51 (the limit resets 23:50)' } }
  const w = watchWorld({ results: [far, { result: 'FAILED doctor · cannot' }], stopAt: 4 })
  await watching(w, () => {
    w.logLines = [ago(1, 'stopping: x')]
  })
  assert.deepEqual(w.napped, [1800])
  assert.ok(w.said.includes('watchdog: the runner stopped (stopping: x): the usage limit stopped the doctor: again in 30 min'))
})

test("a ship waiting for the other runner's turn at the ship lock is not stuck; one held by no runner's process is", async () => {
  const pushing = { ...HUNG, panes: { ...HUNG.panes, 'pr-watch-queue': ['700'] },
    procs: [...HUNG.procs.slice(0, 2), proc('102', '101', 60, 'node /t/runner/ts/cli.mjs ship 3cf1224abcdef'),
      proc('700', '1', 600, 'bash /t/run-queue.sh loop'), proc('777', '700', 60, 'node /t/runner/ts/cli.mjs ship abc7777')],
    lines: [...HUNG.lines, ago(59, '[bugs]   3cf1224 parses'), ago(1, '  abc7777 parses')],   // the feature runner pushes
    files: { '.ship.lock/pid': '777\n' } }
  const w = watchWorld({ ...pushing, alive: ['pr-watch-bugs', 'pr-watch-queue'] })
  assert.equal(await lookOnce(w), false)            // the feature runner's turn: the bug runner waits
  const stray = watchWorld({ ...pushing, files: { '.ship.lock/pid': '999\n', '.ship.lock/for': 'a doctor: release again\n' },
    procs: [...pushing.procs, proc('999', '1', 60, 'bash /t/run-queue.sh release')], results: [{ result: 'READY - doctor · ended the cut' }] })
  assert.equal(await lookOnce(stray), true)
  assert.ok(stray.prompts[0].includes('The ship lock (state/.ship.lock) is held by 999 · bash /t/run-queue.sh release (a ' +
    'doctor: release again).'))
})

test('the same commit hanging again in a new ship gets a doctor again', async () => {
  const w = watchWorld({ ...HUNG, results: [(world) => {
    world.procs = world.procs.filter((p) => p.pid !== '102')
    return { result: 'READY - doctor · ended it' }
  }, { result: 'READY - doctor · ended it again' }] })
  await lookOnce(w)
  w.procs = [...w.procs, proc('103', '101', 240, 'node --no-warnings /t/runner/ts/cli.mjs ship 3cf1224abcdef /x/answer Fix x')]
  w.write('.watchdog-pids', w.read('.watchdog-pids') + '103 0\n')   // a process seen long ago: a new one in a Check is life now
  await lookOnce(w)
  assert.deepEqual(w.tasks, ['doctor', 'doctor'])
})

test('a step run by hand (a push, a ship, a fix, a park) holds the doctor back until it ends', async () => {
  const w = watchWorld({ results: [{ result: 'READY - doctor · ok' }], stopAt: 5 })
  w.running = (pattern) => {
    assert.equal(pattern, HAND)
    return w.looks < 3                              // the hand step ends after two looks
  }
  await watching(w, () => {
    w.logLines = [ago(1, 'stopping: x')]
  })
  assert.deepEqual(w.tasks, ['doctor'])
})

test('a lane gone with no word starts again once, one lane a look; one turned off or stopped with its reason is left',
  async () => {
    const w = watchWorld({ tests: false, lines: [ago(2, '[tools] start: First item.'), ago(1, '[tools]   build session: READY x')],
      files: { '.watchdog-up': 'pr-watch-tools-runner\npr-watch-tests\npr-watch-errors\n', '.off-pr-watch-errors': '' } })
    await lookOnce(w)
    assert.deepEqual(w.started.map((s) => s.split(' ')[0]), ['pr-watch-tools-runner'])
    assert.deepEqual(w.said, ['watchdog: the tools runner stopped with no word of its own (last: build session: READY x): ' +
      'started it again'])
    await lookOnce(w)                               // the tests job gone too: started again; the errors loop is off
    await lookOnce(w)
    assert.deepEqual(w.started.map((s) => s.split(' ')[0]), ['pr-watch-tools-runner', 'pr-watch-tests'])
    const left = watchWorld({ lines: [ago(1, '[tools] stopped (STOP-tools file)')], files: { '.watchdog-up': 'pr-watch-tools-runner\n' } })
    await lookOnce(left)
    assert.deepEqual([left.started, left.tasks], [[], []])
    const stopped = watchWorld({ lines: [ago(5, 'start: x'), ago(4, 'stopped (STOP file)'), ago(2, '  pushed abc1234 to main')],
      files: { '.watchdog-up': 'pr-watch-queue\n' } })   // a doctor's push after the maintainer's stop
    await lookOnce(stopped)
    assert.deepEqual([stopped.started, stopped.tasks], [[], []])
  })

test('the tests job gone with its file at running starts again at one look, said in queue.log; one turned off stays off', async () => {
  const w = watchWorld({ tests: false, files: { 'tests-job.json': '{"state": "running", "tag": "v1.172.8"}' } })   // never seen up
  assert.equal(await lookOnce(w), true)
  assert.deepEqual(w.started, [`pr-watch-tests ${NICE} /t/run-queue.sh tests`])
  assert.deepEqual(w.said, ['watchdog: the tests job stopped with no word of its own: started it again'])
  assert.deepEqual(w.tasks, [])                     // no doctor for a loop that only needs starting
  const off = watchWorld({ tests: false, files: { '.off-pr-watch-tests': '' } })
  await lookOnce(off)
  assert.deepEqual(off.started, [])
})

test('a tools runner gone while it waited for an item starts again', async () => {
  const w = watchWorld({ lines: [ago(9, '[tools] stopping: x'), ago(5, "[tools] the tools' queue is empty: waiting for an item")],
    files: { '.watchdog-up': 'pr-watch-tools-runner\n' }, marks: { tools: { seen: '1\n' } } })
  await lookOnce(w)
  assert.deepEqual(w.started.map((s) => s.split(' ')[0]), ['pr-watch-tools-runner'])
})

test('a runner gone while a step runs by hand is looked at again once it ended', async () => {
  const w = watchWorld({ lines: [ago(2, 'start: x'), ago(1, '  build session: READY abc1234 x')],
    files: { '.watchdog-up': 'pr-watch-queue\n' } })
  w.running = () => true
  await lookOnce(w)
  assert.deepEqual(w.started, [])
  w.running = () => false
  await lookOnce(w)
  assert.deepEqual(w.started.map((s) => s.split(' ')[0]), ['pr-watch-queue'])
})

test("the watchdog's code changing starts the watchdog again on the new files", async () => {
  const w = watchWorld({ stopAt: 5 })
  assert.equal(await watching(w, () => {
    w.codeNow = 'v2'
  }), 0)
  assert.deepEqual([w.looks, w.restarts, w.said], [1, 1, ['watchdog: its code changed: it starts again on the new files']])
})

test('Stop ends the watch and starts nothing', async () => {
  const w = watchWorld({ files: { STOPPED: '' }, stopAt: 1 })
  await watching(w, () => {
    w.logLines = [ago(1, 'stopping: x')]
  })
  assert.deepEqual([w.tasks, w.started], [[], []])
})

test("the doctor's task names the trouble, the log's end, the runner's code, where a fix goes, how, the last line", () => {
  const task = doctorPrompt('/t', '/t/state/queue.log', 'the runner stopped; its last word: "stopping: x"', ['a', 'b'])
  assert.ok(task.startsWith('Trouble in pr-watch\'s development flow: the runner stopped; its last word: "stopping: x". ' +
    "The log (/t/state/queue.log), its last 40 lines:\na\nb\n\nYou are a fresh pr-watch session"))
  assert.ok(task.includes('Read /t/README.md, /t/run-queue.sh (its commands run in node: /t/runner/ts/)'))
  assert.ok(task.includes('/t/run-queue.sh queue-add --force doctor-<name>') && task.includes('/t/run-queue.sh queue-add --force --lane tools doctor-<name>'))
  assert.ok(task.includes('its bold title first, then *(S · bug)*, then what went wrong; it lands in the tools\' queue folder'))
  assert.ok(task.endsWith('or FAILED doctor · <why, for the maintainer>.'))
})

test("a build whose session's steps go on is no hang, though its lane wrote no line for 18 min; its steps stopped, it is",
  async () => {
    const building = { alive: ['pr-watch-queue'], panes: { 'pr-watch-queue': ['100'] },
      procs: [proc('100', '1', 600, 'bash /t/run-queue.sh loop'), proc('101', '100', 600, 'node /t/runner/ts/cli.mjs loop'),
        proc('102', '101', 18, 'node --no-warnings /t/runner/ts/cli.mjs live /t/sessions/1-build.txt build'),
        proc('103', '101', 18, 'claude -p # Who does what')],
      lines: [ago(400, 'start: A.'), ago(394, '  build session: READY abc1234 A.'), ago(18, 'start: B.')] }
    const live = (minutes) => ({ '/t/sessions/1-build.txt': `${step(18, 'start  build session')}\n${step(minutes, 'agent  Review')}\n` })
    const w = watchWorld({ ...building, steps: live(1) })
    assert.equal(await lookOnce(w), false)
    assert.deepEqual([w.tasks, w.said], [[], []])
    const hung = watchWorld({ ...building, steps: live(18), results: [{ result: 'READY - doctor · ended the hung test' }] })
    assert.equal(await lookOnce(hung), true)
    assert.ok(hung.prompts[0].includes("the runner's Build is stuck: it runs 18 min awake (usually 6 min), no new line or step from it"))
  })

test('an Antigravity session whose steps stopped is ended, with no doctor: its runner goes on as Claude', async () => {
  const w = watchWorld({ alive: ['pr-watch-queue'], panes: { 'pr-watch-queue': ['100'] },
    procs: [proc('100', '1', 600, 'bash /t/run-queue.sh loop'), proc('101', '100', 600, 'node /t/runner/ts/cli.mjs loop'),
      proc('102', '101', 18, 'node --no-warnings /t/runner/ts/cli.mjs live /t/sessions/1-build.txt build'),
      proc('103', '101', 18, 'agy -p # Who does what')],
    lines: [ago(400, 'start: A.'), ago(394, '  build session: READY abc1234 A.'), ago(18, 'start: B.')],
    steps: { '/t/sessions/1-build.txt': `${step(18, 'start  build session')}\n${step(18, 'run    tests')}\n` } })
  assert.equal(await lookOnce(w), true)
  assert.deepEqual([w.tasks, w.ended], [[], ['103']])
  assert.deepEqual(w.said, ["watchdog: the runner Build Antigravity session stuck: ended, it goes on as Claude"])
})

test('a build whose steps went on after its doctor gets a doctor again when they stop again; never a restart', async () => {
  const building = { alive: ['pr-watch-queue'], panes: { 'pr-watch-queue': ['100'] },
    procs: [proc('100', '1', 600, 'bash /t/run-queue.sh loop'), proc('101', '100', 600, 'node /t/runner/ts/cli.mjs loop'),
      proc('102', '101', 40, 'node --no-warnings /t/runner/ts/cli.mjs live /t/sessions/1-build.txt build'),
      proc('103', '101', 40, 'claude -p # Who does what')],
    lines: [ago(400, 'start: A.'), ago(394, '  build session: READY abc1234 A.'), ago(40, 'start: B.')] }
  const live = (minutes) => ({ '/t/sessions/1-build.txt': `${step(40, 'start  build session')}\n${step(minutes, 'run    tests')}\n` })
  const steps = live(20)
  const helps = () => {                             // it ended the hung test: the build goes on
    steps['/t/sessions/1-build.txt'] = live(0)['/t/sessions/1-build.txt']
    return { result: 'READY - doctor · ended the hung test' }
  }
  const w = watchWorld({ ...building, steps, results: [helps, helps] })
  assert.equal(await lookOnce(w), true)
  assert.ok(w.prompts[0].includes(`no new line or step from it since ${step(20, '').trim()}.`))
  assert.equal(await lookOnce(w), false)            // its steps go on
  steps['/t/sessions/1-build.txt'] = live(20)['/t/sessions/1-build.txt']   // they stop again
  assert.equal(await lookOnce(w), true)
  assert.deepEqual([w.tasks, w.killed], [['doctor', 'doctor'], []])
})

test("the Mac's sleep is noted at each look; a suite 52 min old that slept 48 of them gets no doctor, awake it does", async () => {
  const suite = { alive: ['pr-watch-tests'], panes: { 'pr-watch-tests': ['100'] },
    lines: [ago(400, 'tests v1.79.0: the full suite, beside the builds'), ago(385, '  suite abc1234: ALL CHECKS PASSED · 15 min'),
      ago(384, 'tests v1.79.0: passed'), ago(52, 'tests v1.80.0: the full suite, beside the builds')],
    files: { '.mac-sleep': `${NOW - 53 * 60} 600\n${NOW - 49 * 60} 600\n` } }
  const slept = watchWorld({ ...suite, asleep: 600 + 48 * 60 })
  assert.equal(await lookOnce(slept), false)
  assert.equal(slept.read('.mac-sleep'), `${NOW - 53 * 60} 600\n${NOW - 49 * 60} 600\n${NOW} ${600 + 48 * 60}\n`)
  const awake = watchWorld({ ...suite, asleep: 600, results: [{ result: 'READY - doctor · ended the hung test' }] })
  assert.equal(await lookOnce(awake), true)
  assert.deepEqual([awake.tasks, awake.read('.mac-sleep')], [['doctor'], `${NOW - 53 * 60} 600\n${NOW} 600\n`])
  const known = `${suite.files['.mac-sleep']}${NOW - 60} ${600 + 48 * 60}\n`   // noted a minute ago
  const unread = watchWorld({ ...suite, files: { '.mac-sleep': known }, asleep: null })   // Python failed: the notes stay
  assert.equal(await lookOnce(unread), false)
  assert.equal(unread.read('.mac-sleep'), known)
})

test('a suite slowed by 47 min of dark wake (the clocks call it awake) gets no doctor; the same 47 min awake, it does',
  async () => {
    const looks = async (dark) => {                 // a look a minute from 47 min ago, the clocks' sleep never moving
      const w = watchWorld({ alive: ['pr-watch-tests'], panes: { 'pr-watch-tests': ['100'] }, asleep: 600, dark,
        lines: [ago(400, 'tests v1.79.0: the full suite, beside the builds'), ago(385, '  suite abc1234: ALL CHECKS PASSED · 15 min'),
          ago(384, 'tests v1.79.0: passed'), ago(52, 'tests v1.80.0: the full suite, beside the builds')],
        files: { '.mac-sleep': `${NOW - 53 * 60} 600\n` }, results: [{ result: 'READY - doctor · ended the hung test' }] })
      for (let m = 47; m >= 0; m--) {
        w.seconds = () => NOW - m * 60
        await lookOnce(w)
      }
      return w
    }
    const dark = await looks(true)
    assert.deepEqual(dark.tasks, [])
    assert.ok(dark.read('.mac-sleep').endsWith(`\n${NOW} ${600 + 47 * 60}\n`))
    assert.equal(dark.read('.mac-dark'), `${NOW} 600 ${47 * 60}\n`)
    const awake = await looks(false)
    assert.deepEqual([awake.tasks, awake.read('.mac-dark')], [['doctor'], `${NOW} 600 0\n`])
  })

test('a suite that hangs 50 min after 6 h asleep is stuck for its 50 min awake, in its line and its prompt', async () => {
  const w = watchWorld({ alive: ['pr-watch-tests'], panes: { 'pr-watch-tests': ['100'] },
    lines: [ago(500, 'tests v1.79.0: the full suite, beside the builds'), ago(485, '  suite abc1234: ALL CHECKS PASSED · 15 min'),
      ago(484, 'tests v1.79.0: passed'), ago(410, 'tests v1.80.0: the full suite, beside the builds')],
    files: { '.mac-sleep': `${NOW - 411 * 60} 600\n${NOW - 405 * 60} 600\n${NOW - 45 * 60} ${600 + 360 * 60}\n` },
    asleep: 600 + 360 * 60, results: [{ result: 'READY - doctor · ended the hung test' }] })
  assert.equal(await lookOnce(w), true)
  assert.ok(w.prompts[0].includes("the tests job's suite is stuck: it runs 50 min awake (usually 15 min)"))
  assert.ok(w.said.includes('watchdog: the tests job suite stuck 50 min (usually 15 min): a doctor session is on it'))
})

test('a release not checked out ends its run: the job waits to try again, no suite is stuck, no doctor', async () => {
  const w = watchWorld({ alive: ['pr-watch-tests'], panes: { 'pr-watch-tests': ['100'] },
    lines: [ago(500, 'tests v1.79.0: the full suite, beside the builds'), ago(485, '  suite abc1234: ALL CHECKS PASSED · 15 min'),
      ago(484, 'tests v1.79.0: passed'), ago(60, 'tests v1.80.0: the full suite, beside the builds'),
      ago(48, "tests v1.80.0: no checkout, trying again: fatal: Unable to create 'x/index.lock': File exists.")] })
  assert.equal(await lookOnce(w), false)
  assert.deepEqual(w.tasks, [])
})

test('every Claude session silent as long as the stuck one: said once, no doctor; one moves again: a doctor', async () => {
  const w = watchWorld({ ...HUNG, claude: NOW - 250 * 60 })
  assert.equal(await lookOnce(w), false)
  assert.equal(await lookOnce(w), false)
  assert.deepEqual(w.tasks, [])
  assert.equal(w.said.filter((s) => s.startsWith('watchdog: Claude is not answering, waiting')).length, 1)
  w.claudeAt = () => NOW - 60
  w.results = [{ result: 'READY - doctor · found nothing' }]
  assert.equal(await lookOnce(w), true)
  assert.deepEqual(w.tasks, ['doctor'])
})

test('unreleased commits: cut when the tag is 1 h old, also at 21:30 when the last was yesterday; not at 30 min, not twice in an hour', async () => {
  const at = (h) => new Date(2026, 9, 23, h, 30).getTime() / 1000
  const run = async (now, tagAt, unreleased) => {
    const w = watchWorld({ stopAt: 2 })
    w.seconds = () => now
    w.tagTime = tagAt
    w.unreleasedNow = unreleased
    await watch(w)
    return w
  }
  assert.equal((await run(at(14), at(14) - 1800, true)).started.length, 0)       // 30 min old
  assert.equal((await run(at(14), at(14) - 3600, true)).started.length, 1)       // 1 h old
  assert.equal((await run(at(14), at(14) - 3600, false)).started.length, 0)      // nothing after the tag
  assert.equal((await run(at(21), at(21) - 24 * 3600, true)).started.length, 1)  // 21:30, none today yet
  assert.equal((await run(at(21), at(21) - 1800, true)).started.length, 0)       // 21:30, one came today
  const w = await run(at(14), at(14) - 3600, true)
  assert.deepEqual(w.started, ['pr-watch-release-again LANE= /t/run-queue.sh release'])
  assert.equal(w.said.at(-1), 'watchdog: unreleased commits on main: release cut')
})

test('a release that failed and is tagged on origin since gets no doctor and no cut', async () => {
  const w = watchWorld({ stopAt: 4, alive: ['pr-watch-queue'] })
  w.taggedNow = ['v1.80.0']
  await watching(w, () => {
    w.logLines = [ago(1, '  release v1.80.0 failed (see x)')]
  })
  assert.deepEqual([w.tasks, w.started], [[], []])
  assert.deepEqual(w.said.filter((l) => !l.includes('is on it')), ['watchdog: the runner release v1.80.0 failed, since released'])
})

// One pass of the watch loop: its sleep, its looks
async function pass(w) {
  const from = w.looks
  w.stopped = () => w.looks >= from + 2
  await watch(w)
}

test("the three systems' daily run starts in a session of its own once a day: not again that day, not while it runs", async () => {
  const w = watchWorld({ files: { '.watchdog-systems': `${NOW - 25 * 3600}\n` } })
  await pass(w)
  assert.deepEqual(w.started, ['pr-watch-systems LANE=refactor /t/run-queue.sh systems-day'])
  assert.equal(w.read('.watchdog-systems'), `${NOW}\n`)
  await pass(w)                                     // it runs still: no second
  assert.equal(w.started.length, 1)
  w.tmux.delete('pr-watch-systems')
  await pass(w)                                     // it ended, and the day has not gone by
  assert.equal(w.started.length, 1)
  w.seconds = () => NOW + 24 * 3600
  await pass(w)                                     // a day later
  assert.equal(w.started.filter((s) => s.startsWith('pr-watch-systems')).length, 2)   // the finder starts too
})

test("the three systems' daily run: with no file yet the first look starts it; after Stop none starts", async () => {
  const fresh = watchWorld()
  fresh.remove('.watchdog-systems')                   // no file yet (a new Mac): the first look starts it
  await pass(fresh)
  assert.equal(fresh.started.length, 1)
  const stopped = watchWorld({ stopAt: 1 })           // Stop is there at its first sleep
  await watch(stopped)
  assert.deepEqual(stopped.started, [])
})

test("a systems look that fails is one line, never the watchdog's end", async () => {
  const w = watchWorld({ files: { '.watchdog-systems': `${NOW - 25 * 3600}\n` } })
  w.start = () => {
    throw new Error('tmux is gone')
  }
  await pass(w)
  assert.deepEqual(w.said.filter((l) => /systems look/.test(l)), ['watchdog: systems look failed (tmux is gone)'])
})

test('with one Refactor builder the watchdog leaves pr-watch-refactor-2 alone', async () => {
  const files = { '.watchdog-up': 'pr-watch-refactor-2\n' }
  const two = watchWorld({ files })
  await lookOnce(two)
  assert.deepEqual(two.started.map((c) => c.split(' ')[0]), ['pr-watch-refactor-2'], 'two builders: a gone one starts again')
  const one = watchWorld({ files: { ...files, 'sessions.json': '{"refactor":{"builders":1}}' } })
  await lookOnce(one)
  assert.deepEqual([one.started, one.tasks, one.said], [[], [], []])
})

test("the Refactor finder pass starts in a session of its own once a day: not again that day, not while it runs", async () => {
  const w = watchWorld({ files: { '.watchdog-finder': `${NOW - 25 * 3600}\n` } })
  await pass(w)
  assert.deepEqual(w.started, ['pr-watch-finder LANE=refactor /t/run-queue.sh refactor-find'])
  assert.equal(w.read('.watchdog-finder'), `${NOW}\n`)
  await pass(w)                                     // it runs still: no second
  assert.equal(w.started.length, 1)
})
