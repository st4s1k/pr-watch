// A runner's ask at the usage gate (gateask.mjs): the figures from the dev board's own read (a stand-in
// devboard/progress.mjs in a temp tools folder), the claim one the gate lets go leaves for the others, one ask at a
// time, a read that fails said, no read with the gate off. Temp folders only, never the live state/.
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { askGate } from '../gateask.mjs'

// The board's read: the feature runner builds an item of 2 M units (0.5 spent), the bug runner's next costs 3, the
// tools runner's 2; 1 % of the week is 10 M units
const item = (title, cost, building = false) => ({ n: 1, title, size: 'S', kind: 'bug', building, cost, ...(building ? { spent: 0.5 } : {}) })
const BOARD = {
  queue: { next: [item('a', 2, true)] },
  bugs: { queue: { next: [item('x', 3)] } },
  tools: { queue: { next: [item('t', 2)] } },
  usage: { week_unit: 10 },
}

// A tools folder whose devboard/progress.mjs runs <code> (what it was asked kept beside it), its state/, and a runner
// of <lane> in it; what it said and how often it slept
function runner(code, lane = 'bugs') {
  const t = mkdtempSync(join(tmpdir(), 'gateask.'))
  mkdirSync(join(t, 'devboard'))
  mkdirSync(join(t, 'state'))
  writeFileSync(join(t, 'devboard', 'progress.mjs'), "import { writeFileSync } from 'node:fs'\n" +
    "writeFileSync(new URL('./asked', import.meta.url), process.argv.slice(2).join(' '))\n" + code)
  const said = []
  const w = { say: (line) => said.push(line), sleep: () => {}, said }
  return { t, f: { t, s: join(t, 'state'), pauses: lane }, w }
}
const prints = (board) => `console.log(${JSON.stringify(JSON.stringify(board))})`
const claims = (t) => JSON.parse(readFileSync(join(t, 'state', '.gate-claims.json'), 'utf8'))

test("the bug runner's next build and the feature runner's build in flight, from the board's own read", () => {
  const { t, f, w } = runner(prints(BOARD))
  try {
    let asked = null
    assert.equal(askGate(f, w, (figures) => (asked = figures, true)), true)
    assert.deepEqual(asked, ['--cost', '0.3', '--running', '0.15'])
    assert.equal(readFileSync(join(t, 'devboard', 'asked'), 'utf8'), '--peek --json')   // never marks the look as seen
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
  for (const code of ['process.exit(1)', "console.log('not json')"]) {
    const { t, f, w } = runner(code)
    try {
      let asked = null
      askGate(f, w, (figures) => (asked = figures, true))
      assert.deepEqual([asked, w.said], [[], ['the usage gate could not read the dev board: it looks at the week alone this time']], code)
    } finally {
      rmSync(t, { recursive: true })
    }
  }
  const { t, f, w } = runner(prints(BOARD))
  try {
    for (const gate of ['{"points": 0, "on": false}', '{"mode": "whole"}']) {   // the old switch off, and the choice
      writeFileSync(join(t, 'state', 'gate.json'), gate)
      let asked = null
      askGate(f, w, (figures) => (asked = figures, true))
      assert.deepEqual([asked, existsSync(join(t, 'devboard', 'asked'))], [null, false], gate)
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
