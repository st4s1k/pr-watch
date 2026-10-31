// A runner's ask at the usage gate (gateask.mjs): the figures from the dev board's own read (a stand-in program at
// board-window/target/release/board-window in a temp tools folder; and the real program on the saved state folder of builds
// waiting for room, whose figures node gave once and kept as a file), the claim one the gate lets go leaves for the others,
// one ask at a time, a read that fails said, no read with the gate off. Temp folders only, never the live state/.
import assert from 'node:assert/strict'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { OLD, PROGRESS_MARK, programOf } from '../boardread.mjs'
import { askGate } from '../gateask.mjs'
import { caseWorld, program, withEnv } from './boardkit.mjs'

// The board's read: the feature runner builds an item of 2 M units (0.5 spent), the bug runner's next costs 3, the
// tools runner's 2; 1 % of the week is 10 M units
const item = (title, cost, building = false) => ({ n: 1, title, size: 'S', kind: 'bug', building, cost, ...(building ? { spent: 0.5 } : {}) })
const BOARD = {
  queue: { next: [item('a', 2, true)] },
  bugs: { queue: { next: [item('x', 3)] } },
  tools: { queue: { next: [item('t', 2)] } },
  usage: { week_unit: 10 },
}

// A tools folder whose board-window/target/release/board-window runs <code>, a shell script (what it was asked kept beside
// it), its state/, and a runner of <lane> in it; what it said and how often it slept
function runner(code, lane = 'bugs') {
  const t = mkdtempSync(join(tmpdir(), 'gateask.'))
  mkdirSync(join(t, 'board-window', 'target', 'release'), { recursive: true })
  mkdirSync(join(t, 'state'))
  writeFileSync(programOf(t), `#!/bin/sh\n# ${PROGRESS_MARK}\necho "$@" > "$(dirname "$0")/asked"\n${code}\n`)
  chmodSync(programOf(t), 0o755)
  const said = []
  const w = { say: (line) => said.push(line), sleep: () => {}, said }
  return { t, f: { t, s: join(t, 'state'), pauses: lane }, w }
}
const askedOf = (t) => readFileSync(join(dirname(programOf(t)), 'asked'), 'utf8').trim()
const prints = (board) => `cat <<'EOF'\n${JSON.stringify(board)}\nEOF`
const claims = (t) => JSON.parse(readFileSync(join(t, 'state', '.gate-claims.json'), 'utf8'))

test("the bug runner's next build and the feature runner's build in flight, from the board's own read", () => {
  const { t, f, w } = runner(prints(BOARD))
  try {
    let asked = null
    assert.equal(askGate(f, w, (figures) => (asked = figures, true)), true)
    assert.deepEqual(asked, ['--cost', '0.3', '--running', '0.15'])
    assert.equal(askedOf(t), `progress ${t} --json --peek`)                  // never marks the look as seen
    assert.deepEqual(Object.keys(claims(t)), ['bugs'])                     // let go: its claim on x
    assert.equal(claims(t).bugs.title, 'x')
    assert.equal(existsSync(join(t, 'state', '.gate-ask')), false)         // its turn over
  } finally {
    rmSync(t, { recursive: true })
  }
})

test('a claim counts for the runners that ask after it; a wait leaves none', () => {
  const { t, f, w } = runner(prints(BOARD))
  try {
    askGate(f, w, () => true)                                              // the bug runner goes with x: 3
    let asked = null
    assert.equal(askGate({ ...f, pauses: 'tools' }, w, (figures) => (asked = figures, false)), false)
    assert.deepEqual(asked, ['--cost', '0.2', '--running', '0.45'])        // a's 1.5 left and x's 3
    assert.deepEqual(Object.keys(claims(t)), ['bugs'])                     // the tools runner waits: no claim of its own
  } finally {
    rmSync(t, { recursive: true })
  }
})

test('a read that fails is said, the gate then looks at the week alone; with the gate off there is no read', () => {
  const failures = [['echo "fetch: boom" >&2; exit 1', 'fetch: boom'], ['exit 1', 'the devboard program ended with 1'],
    ['echo not json', 'the devboard program printed no JSON']]
  for (const [code, why] of failures) {
    const { t, f, w } = runner(code)
    try {
      let figures = null
      askGate(f, w, (given) => (figures = given, true))
      assert.deepEqual([figures, w.said], [[], [`the usage gate could not read the dev board (${why}): it looks at the week alone this time`]], code)
    } finally {
      rmSync(t, { recursive: true })
    }
  }
  const { t, f, w } = runner(prints(BOARD))
  try {
    for (const gate of ['{"points": 0, "on": false}', '{"mode": "whole"}']) {   // the old switch off, and the choice
      writeFileSync(join(t, 'state', 'gate.json'), gate)
      let figures = null
      askGate(f, w, (given) => (figures = given, true))
      assert.deepEqual([figures, existsSync(join(dirname(programOf(t)), 'asked'))], [null, false], gate)
    }
  } finally {
    rmSync(t, { recursive: true })
  }
})

test('one ask at a time: a lock another runner holds is waited for, one left by a runner that died is taken over', () => {
  const { t, f, w } = runner(prints(BOARD))
  const lock = join(t, 'state', '.gate-ask')
  try {
    mkdirSync(lock)
    let slept = 0
    const waits = { ...w, sleep: () => (++slept === 2 && rmSync(lock, { recursive: true })) }   // its ask ends
    assert.equal(askGate(f, waits, () => true), true)
    assert.equal(slept, 2)
    mkdirSync(lock)
    const old = new Date(Date.now() - 4 * 60000)
    utimesSync(lock, old, old)
    assert.equal(askGate(f, { ...w, sleep: () => assert.fail('no wait for a dead lock') }, () => true), true)
    assert.equal(existsSync(lock), false)
  } finally {
    rmSync(t, { recursive: true })
  }
})

test('the whole week: the gate never asks the usage tool, so a tool that fails to start cannot park a runner', () => {
  const { t, f, w } = runner(prints(BOARD))
  try {
    writeFileSync(join(t, 'state', 'gate.json'), '{"mode": "whole"}')
    writeFileSync(join(t, 'state', 'gate-held.json'), '{}')
    let asked = false
    assert.equal(askGate(f, w, () => (asked = true, false)), true)
    assert.deepEqual([asked, existsSync(join(t, 'state', 'gate-held.json'))], [false, false])
  } finally {
    rmSync(t, { recursive: true })
  }
})

test("the room case: the real program gives each runner the figures node's gate gave, kept as a file", () => {
  program()
  const want = JSON.parse(readFileSync(new URL('../../../board-window/tests/progress/room/room.json', import.meta.url), 'utf8'))
  const w = caseWorld('room')
  try {
    for (const lane of ['queue', 'bugs', 'testfix', 'tools', 'rust']) {
      let figures = null
      const said = []
      const f = { t: w.t, s: join(w.t, 'state'), pauses: lane }
      withEnv(w.env, () => askGate(f, { say: (l) => said.push(l), sleep: () => {} }, (given) => (figures = given, true)))
      assert.deepEqual([lane, figures, said], [lane, want[lane].args, []])
      const claim = (() => { try { return JSON.parse(readFileSync(join(w.t, 'state', '.gate-claims.json'), 'utf8'))[lane] } catch { return undefined } })()
      assert.deepEqual(want[lane].claim ? { title: claim?.title, cost: claim?.cost } : null, want[lane].claim, lane)
      rmSync(join(w.t, 'state', '.gate-claims.json'), { force: true })       // each runner asks on its own
    }
  } finally {
    rmSync(w.root, { recursive: true })
  }
})

test('a program that is not built is said, and the gate looks at the week alone', () => {
  const w = caseWorld('room', { link: false })
  try {
    let figures = null
    const said = []
    withEnv(w.env, () => askGate({ t: w.t, s: join(w.t, 'state'), pauses: 'bugs' }, { say: (l) => said.push(l), sleep: () => {} }, (given) => (figures = given, true)))
    assert.deepEqual([figures, said], [[], ['the usage gate could not read the dev board (the devboard program is not built): it looks at the week alone this time']])
  } finally {
    rmSync(w.root, { recursive: true })
  }
})

test('a program with no progress command is not run: an older build would open the window; the gate looks at the week alone', () => {
  const { t, f, w } = runner('exit 0')
  try {
    writeFileSync(programOf(t), '#!/bin/sh\necho "$@" > "$(dirname "$0")/asked"\n')   // an older build: it says no such command
    let figures = null
    askGate(f, w, (given) => (figures = given, true))
    assert.deepEqual([figures, w.said, existsSync(join(dirname(programOf(t)), 'asked'))],
      [[], [`the usage gate could not read the dev board (${OLD}): it looks at the week alone this time`], false])
  } finally {
    rmSync(t, { recursive: true })
  }
})
