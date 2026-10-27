// Build now on the board (the maintainer, 2026-10-27, mockup pick A): the queue row under the pointer ends with
// [ Build now ] (after [ Park ]); a press asks once on the row: "Build this now, past the gate and Pause? About 0.2 % ·
// [ Yes ] [ No ]" (80 columns: "Build now, past the gate and Pause? 0.2 %"); No puts the row back, Yes runs
// run-queue.sh build-now <list> <title>. Then the row reads "next · by you" at the top of its list, above the "builds
// pause here" line, and In flight says "then: <title> · by you" while another build runs. The reader marks the item from
// state/build-now-<lane>.json (reader/buildnow.ts). Run: claude plugin test dev/devboard
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { RUNNING, TOOLS_HELD } from './fixtures.ts'
import { clickTitle, drawn, opened, stubs, TOOLS } from './kit.tsx'
import { askLine } from '../hooks/components/QueueList.tsx'
import { queueCuts } from '../hooks/lists.ts'
import { withNext } from '../hooks/reader/buildnow.ts'

const IN = { in: 'hit-queue' }
const SECOND = RUNNING.queue!.next![1]!.title
const DATA = { ...RUNNING, queue: { ...RUNNING.queue!, next: RUNNING.queue!.next!.map((i, k) => (k === 1 ? { ...i, window_pct: 0.2 } : i)) } }
const asked = (calls: { runs: string[][] }) => calls.runs.filter((argv) => argv.includes('build-now'))

test('the hovered row ends with [ Build now ]; the others and no hover have none', async ($, on) => {
  stubs(on, [DATA])
  const ui = await opened($, 140)
  expect(await drawn(ui, 'queue')).not.toContain('[ Build now ]')
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  expect(await drawn(ui, 'queue')).toContain('[ Build now ]')
  expect(await drawn(ui, 'queue')).toContain('[ Park ]')
  await ui.pointer({ type: 'leave', x: 20, y: 1, ...IN })
  expect(await drawn(ui, 'queue')).not.toContain('[ Build now ]')
})

const ASK = askLine(DATA.queue.next[1]!, 200)                       // where [ Yes ] and [ No ] stand on the row at 140 columns

test('a press on [ Build now ] asks once on the row with the estimate; No puts the row back, nothing runs', async ($, on) => {
  const { calls } = stubs(on, [DATA])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  await ui.pointer({ type: 'down', x: 138, y: 1, button: 'left', ...IN })
  const ask = await drawn(ui, 'queue')
  expect(ask).toContain('Build this now, past the gate and Pause? About 0.2 % · [ Yes ] [ No ]')
  expect(ask).not.toContain(SECOND.slice(0, 20))
  expect(asked(calls)).toEqual([])
  await ui.pointer({ type: 'down', x: ASK.no + 2, y: 1, button: 'left', ...IN })
  expect(asked(calls)).toEqual([])
  expect(await drawn(ui, 'queue')).toContain(SECOND.slice(0, 20))
  expect(await drawn(ui, 'queue')).not.toContain('[ Yes ]')
})

test('Yes runs build-now; the row reads "next · by you" first in its list, In flight says then: ... · by you', async ($, on) => {
  const { calls } = stubs(on, [DATA])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  await ui.pointer({ type: 'down', x: 138, y: 1, button: 'left', ...IN })
  await ui.pointer({ type: 'down', x: ASK.yes + 2, y: 1, button: 'left', ...IN })
  expect(asked(calls)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'build-now', 'queue', SECOND]])
  await ui.pointer({ type: 'leave', x: 20, y: 1, ...IN })
  const text = await drawn(ui, 'queue')
  expect(text).toContain('next · by you')
  expect(text.indexOf(SECOND.slice(0, 20))).toBeLessThan(text.indexOf(DATA.queue.next[0]!.title.slice(0, 20)))
  expect(await drawn(ui, 'flight')).toContain('then: ' + SECOND.slice(0, 20))
  expect(await drawn(ui, 'flight')).toContain('· by you')
})

test('a hovered tools row ends with [ Park ] [ Build now ]; Yes runs build-now tools <title>', async ($, on) => {
  const row = TOOLS_HELD.queue.next[1]!
  const { calls } = stubs(on, [{ ...RUNNING, tools: TOOLS_HELD }])
  const ui = await opened($, 140)
  await clickTitle(ui, 'group-tools-title')                           // the Tools lane is folded at first
  const inTools = { in: 'hit-tools' }
  await ui.pointer({ type: 'move', x: 20, y: 1, ...inTools })
  expect(await drawn(ui, 'tools')).toContain('[ Park ] [ Build now ]')
  await ui.pointer({ type: 'down', x: 138, y: 1, button: 'left', ...inTools })
  await ui.pointer({ type: 'down', x: askLine(row, 200).yes + 2, y: 1, button: 'left', ...inTools })
  expect(asked(calls)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'build-now', 'tools', row.title]])
  await ui.pointer({ type: 'leave', x: 20, y: 1, ...inTools })
  expect(await drawn(ui, 'tools')).toContain('next · by you')
})

test('a row that is next by you has no [ Build now ]', async ($, on) => {
  stubs(on, [{ ...DATA, queue: { ...DATA.queue, next: withNext(DATA.queue.next, SECOND) } }])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 20, y: 0, ...IN })
  expect(await drawn(ui, 'queue')).toContain('[ Park ]')
  expect(await drawn(ui, 'queue')).not.toContain('[ Build now ]')
})

test('the reader puts the requested item first among the waiting, after the one being built; a missing title changes nothing', () => {
  const items = [{ n: 1, title: 'Built.', size: 'S', kind: 'bug', building: true }, { n: 2, title: 'A.', size: 'S', kind: 'bug', building: false },
    { n: 3, title: 'B.', size: 'M', kind: 'feature', building: false }]
  expect(withNext(items, 'B').map((i) => i.title)).toEqual(['Built.', 'B.', 'A.'])
  expect(withNext(items, 'B')[1]!.next).toBe('you')
  expect(withNext(items, 'Built.')).toEqual(items)
  expect(withNext(items, 'Nope')).toEqual(items)
})

test('the paused lane\'s "builds pause here" line stands under the row that is next by you', () => {
  const d = { ...RUNNING, runner: { ...RUNNING.runner, paused: { since: '10:00', until: '16:56', why: 'usage' } },
    flight: null, queue: { ...RUNNING.queue!, next: withNext(RUNNING.queue!.next!, SECOND) } } as never
  const line = queueCuts(d).queue.find((c) => c.gate)
  expect(line?.at).toBe(1)                                          // after the row that is next, before the others
})
