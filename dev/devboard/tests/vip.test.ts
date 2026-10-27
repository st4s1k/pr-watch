// VIP on the board (the maintainer, 2026-10-27: "let it be a beautiful color [VIP]"): the queue row under the pointer ends
// with [ Park ] [ VIP ], a VIP row with [ Park ] [ un-VIP ]; a press runs run-queue.sh vip (unvip) <list> <title>, no
// question, and the row moves at once. VIP rows sit at the top of their list in mark order, each with a [VIP] tag, and the
// "builds pause here" line stands under the last of them. The reader marks the items from state/vip-<lane>.json
// (reader/vip.ts). Run: claude plugin test dev/devboard
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { RUNNING, TOOLS_HELD } from './fixtures.ts'
import { clickTitle, drawn, opened, stubs, TOOLS } from './kit.tsx'
import { queueCuts } from '../hooks/lists.ts'
import { withVips } from '../hooks/reader/vip.ts'

const IN = { in: 'hit-queue' }
const FIRST = RUNNING.queue!.next![0]!.title
const SECOND = RUNNING.queue!.next![1]!.title
const THIRD = RUNNING.queue!.next![2]!.title
const marked = (d: typeof RUNNING, titles: string[]) => ({ ...d, queue: { ...d.queue!, next: withVips(d.queue!.next!, titles) } })
const ran = (calls: { runs: string[][] }, word: string) => calls.runs.filter((argv) => argv.includes(word))

test('the hovered row ends with [ Park ] [ VIP ]; the others and no hover have none', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect(await drawn(ui, 'queue')).not.toContain('[ VIP ]')
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  expect(await drawn(ui, 'queue')).toContain('[ Park ] [ VIP ]')
  await ui.pointer({ type: 'leave', x: 20, y: 1, ...IN })
  expect(await drawn(ui, 'queue')).not.toContain('[ VIP ]')
})

test('a press on [ VIP ] runs vip with no question; the row reads [VIP] first in its list, In flight says then: ... · by you', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 20, y: 1, ...IN })
  await ui.pointer({ type: 'down', x: 138, y: 1, button: 'left', ...IN })
  expect(ran(calls, 'vip')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'vip', 'queue', SECOND]])
  await ui.pointer({ type: 'leave', x: 20, y: 1, ...IN })
  const text = await drawn(ui, 'queue')
  expect(text).toContain('[VIP] ' + SECOND.slice(0, 20))
  expect(text.indexOf(SECOND.slice(0, 20))).toBeLessThan(text.indexOf(FIRST.slice(0, 20)))
  expect(await drawn(ui, 'flight')).toContain('then: ' + SECOND.slice(0, 20))
})

test('a VIP row ends with [ Park ] [ un-VIP ]; a press on it runs unvip', async ($, on) => {
  const { calls } = stubs(on, [marked(RUNNING, [SECOND])])
  const ui = await opened($, 140)
  await ui.pointer({ type: 'move', x: 20, y: 0, ...IN })
  expect(await drawn(ui, 'queue')).toContain('[ Park ] [ un-VIP ]')
  await ui.pointer({ type: 'down', x: 138, y: 0, button: 'left', ...IN })
  expect(ran(calls, 'unvip')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'unvip', 'queue', SECOND]])
  expect(ran(calls, 'vip')).toEqual([])
})

test('a hovered tools row ends with [ Park ] [ VIP ]; a press runs vip tools <title>', async ($, on) => {
  const row = TOOLS_HELD.queue.next[1]!
  const { calls } = stubs(on, [{ ...RUNNING, tools: TOOLS_HELD }])
  const ui = await opened($, 140)
  await clickTitle(ui, 'group-tools-title')                           // the Tools lane is folded at first
  const inTools = { in: 'hit-tools' }
  await ui.pointer({ type: 'move', x: 20, y: 1, ...inTools })
  expect(await drawn(ui, 'tools')).toContain('[ Park ] [ VIP ]')
  await ui.pointer({ type: 'down', x: 138, y: 1, button: 'left', ...inTools })
  expect(ran(calls, 'vip')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'vip', 'tools', row.title]])
  await ui.pointer({ type: 'leave', x: 20, y: 1, ...inTools })
  expect(await drawn(ui, 'tools')).toContain('[VIP] ')
})

test('the reader puts the marked items first among the waiting, after the one being built, in mark order; a missing title changes nothing', () => {
  const items = [{ n: 1, title: 'Built.', size: 'S', kind: 'bug', building: true }, { n: 2, title: 'A.', size: 'S', kind: 'bug', building: false },
    { n: 3, title: 'B.', size: 'M', kind: 'feature', building: false }, { n: 4, title: 'C.', size: 'S', kind: 'bug', building: false }]
  expect(withVips(items, ['C', 'B']).map((i) => i.title)).toEqual(['Built.', 'C.', 'B.', 'A.'])
  expect(withVips(items, ['C', 'B']).map((i) => !!i.vip)).toEqual([false, true, true, false])
  expect(withVips(items, ['Built.', 'Nope'])).toEqual(items)
})

test('two VIP rows on a held runner: rows 1-2 are [VIP], then "builds pause here", then the rest', () => {
  const held = { ...RUNNING, runner: { ...RUNNING.runner, paused: { since: '10:00', until: '16:56', why: 'usage', next_look: '' } }, flight: null }
  const d = marked(held, [THIRD, SECOND]) as never
  const line = queueCuts(d).queue.find((c) => c.gate)
  expect(line?.at).toBe(2)                                          // after the two VIP rows, before the others
})

test('your pause here on a VIP row keeps the lines in order: the gate line stays under the VIP rows', () => {
  const held = { ...RUNNING, runner: { ...RUNNING.runner, paused: { since: '10:00', until: '16:56', why: 'usage', next_look: '' } }, flight: null }
  const d = { ...marked(held, [SECOND]), pause_at: { queue: SECOND } } as never
  const ats = queueCuts(d).queue.map((c) => c.at)
  expect(ats).toEqual([...ats].sort((a, b) => a - b))
})
