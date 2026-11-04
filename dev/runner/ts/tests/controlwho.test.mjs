// queue.log says who pressed: a board press (PRW_BY=board) is "by you, on the board", a command from a shell "by Claude,
// from the command line"; Pause, Resume, Start, Stop and a setting change each leave a line.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pause, resume, startOne, stopAfter } from '../control.ts'
import { controlWorld } from './controlkit.mjs'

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
