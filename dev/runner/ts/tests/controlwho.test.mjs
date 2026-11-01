// queue.log says who pressed: a board press (PRW_BY=board) is "by you, on the board", a command from a shell "by Claude,
// from the command line"; Pause, Resume, Start, Stop and a setting change each leave a line.
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { pause, resume, startOne, stopAfter } from '../control.ts'
import { controlWorld } from './controlkit.mjs'
import { tempDir } from './tempdir.mjs'

const BOARD = 'by you, on the board'
const SHELL = 'by Claude, from the command line'

test('Pause and Resume say who did it', () => {
  for (const [board, who] of [[true, BOARD], [false, SHELL]]) {
    const w = controlWorld({ board })
    pause(w, 'bugs')
    resume(w, 'bugs')
    assert.match(w.said[0], new RegExp(`paused ${who}`))
    assert.match(w.said[1], new RegExp(`resumed the bug runner, ${who}`))
  }
})

test('Start and Stop leave a line that says who', () => {
  const w = controlWorld({ board: true })
  startOne(w, 'start-tools')
  stopAfter(w, 'stop-bugs')
  assert.match(w.said[0], new RegExp(`start: the tools runner runs, ${BOARD}`))
  assert.match(w.said[1], new RegExp(`stop: the bug runner stops after the item it runs now, ${BOARD}`))
})

test('a setting change says its name, old and new, and who', async (t) => {
  const d = tempDir(t, 'who')
  mkdirSync(join(d, 'state'))
  const saved = { t: process.env.PR_WATCH_TOOLS, by: process.env.PRW_BY }
  process.env.PR_WATCH_TOOLS = d
  process.env.PRW_BY = 'board'
  t.after(() => {
    for (const [k, v] of [['PR_WATCH_TOOLS', saved.t], ['PRW_BY', saved.by]]) v === undefined ? delete process.env[k] : (process.env[k] = v)
  })
  const { main } = await import('../tools/set-setting.mjs')
  const log = () => readFileSync(join(d, 'state', 'queue.log'), 'utf8')
  main(['bugs', 'build.effort', 'high'])
  main(['bugs', 'workflows', 'true'])
  assert.match(log(), /setting: bugs build\.effort: \S+ → high, by you, on the board/)
  assert.match(log(), /setting: bugs workflows: off → on, by you, on the board/)
  main(['by-size', 'build', 'XL', 'max'])                           // by-size <stage> <size> <effort>
  assert.match(log(), /setting: by size build XL: xhigh → max, by you, on the board/)
  assert.throws(() => main(['by-size', 'S', 'high']), /usage/)       // the old form with no stage
})
