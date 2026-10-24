// A Done or Parked row's whole title on hover, in every lane (the maintainer, 2026-10-25: "new parked and done don't show
// full text on hover in devboard"): with the pointer on a row in its part's hit layer (parkedhit.tsx), the row unfolds in
// place to its whole title, wrapped under it; away, it folds back to one line with "…". As a queue's (queuehover.test.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, ToolsDone } from '../hooks/model.ts'
import { PARKED_ROWS, SHIPPING } from './fixtures.ts'
import { clickTitle, drawn, opened, stubs } from './kit.tsx'

const LONG = 'A story\'s session shows its PRs\' state in a status line at the bottom of its window, written by code, ' +
  'one line per PR of the story, from the same state the cards show'
const END = 'the cards show'               // the end of the title, on its last line
const done = (title: string): ToolsDone => ({ title, time: '15:30', day: '10-24 15:30', sha: 'fabd493' })
const parked = [{ ...PARKED_ROWS[0]!, title: LONG }, PARKED_ROWS[1]!]
const DATA: BoardData = { ...SHIPPING, done: { queue: [done(LONG)], bugs: [done(LONG)], testfix: [done(LONG)] },
  parked: { queue: parked, bugs: parked, testfix: parked, tools: parked },
  tools: { ...SHIPPING.tools!, done: [done(LONG)] } }

for (const key of ['queueDone', 'bugsDone', 'testfixDone', 'queueParked', 'bugsParked', 'testfixParked', 'toolsParked', 'done']) {
  test(key + ': on a row, it unfolds to the whole title; away, it folds back', async ($, on) => {
    stubs(on, [DATA])
    const ui = await opened($, 100)
    if (key === 'done' || key === 'toolsParked') await clickTitle(ui, 'group-tools-title')      // the tools group opens
    const IN = { in: 'hit-' + key }
    expect(await drawn(ui, key)).not.toContain(END)
    await ui.pointer({ type: 'move', x: 20, y: 0, ...IN })
    expect(await drawn(ui, key)).toContain(END)
    await ui.pointer({ type: 'leave', x: 20, y: 0, ...IN })
    expect(await drawn(ui, key)).not.toContain(END)
  })
}
