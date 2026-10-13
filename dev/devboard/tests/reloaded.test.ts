// A board reloaded mid-session (its files changed: a merge, a save; the mod reloads by itself) starts its module over
// and sees no terminal's session start: it asks which terminal at its first draw, so Ghostty keeps the week's chart
// (the maintainer, 2026-10-14: "for some reason usage graph is gone"). In a file of its own: the module is fresh here.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Usage, WeekSeries } from '../hooks/model.ts'
import { SHIPPING } from './fixtures.ts'
import { CLONE, pane, stubs } from './kit.tsx'

const SERIES: WeekSeries = { points: [[10, 2], [20, 10], [30, 25], [40, 44]], from: 0, opens: 92.86, days: ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'] }
const USAGE: Usage = { ...SHIPPING.usage!, week: 44, calendar: 28, pace: '16 % ahead', gate_points: 25, series: SERIES }

test('reloaded in Ghostty, its session start saying no surface, its first draw has the week as a chart', async ($, on) => {
  stubs(on, [{ ...SHIPPING, usage: USAGE }], { term: 'ghostty' })
  await $.session.start({ isInteractive: true, cwd: CLONE } as never)
  await $.command.run({ command: 'devboard', args: '' } as never)
  const ui = await $.ui.mount({ ...pane(140), surface: 'terminal' } as never)
  expect((await ui.find({ key: 'week-chart' }))?.type).toBe('Image')
})
