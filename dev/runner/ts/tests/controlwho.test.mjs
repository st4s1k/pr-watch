// queue.log says who pressed: a board press (PRW_BY=board) is "by you, on the board", a command from a shell "by Claude,
// from the command line"; Pause, Resume, Start, Stop and a setting change each leave a line.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { pause, resume, startOne, startTests, stopAfter } from '../control.ts'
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
  assert.match(w.said[0], new RegExp(`started: the tools runner runs, ${BOARD}`))
  assert.match(w.said[1], new RegExp(`stop: the bug runner stops after the item it runs now, ${BOARD}`))
})

// The readers (devboard, runner) take any " start: " line for an item's build start, so a Start press, which builds
// nothing, never says "start:" (2026-11-07: the Features lane showed "the item being built, "the runner runs…", has no item file")
test('a Start press is no item start in queue.log', () => {
  for (const command of ['start-queue', 'start-bugs', 'start-testfix', 'start-tools', 'start-refactor']) {
    const w = controlWorld({ board: false })
    startOne(w, command)
    assert.doesNotMatch(`2026-11-07 02:09 ${w.said[0]}`, /(^| )start: /, command)
    assert.match(w.said[0], new RegExp(`started: .*${SHELL}`), command)
  }
  const w = controlWorld({ board: false })
  startTests(w)
  assert.doesNotMatch(`2026-11-07 02:09 ${w.said[0]}`, /(^| )start: /)
  assert.match(w.said[0], /^tests: started: the tests job runs/)
})
