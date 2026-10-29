// VIP on the board (the maintainer, 2026-10-27: "let it be a beautiful color [VIP]"): the queue row under the pointer ends
// with [ Park ] [ VIP ], a VIP row with [ Park ] [ un-VIP ]; a press runs run-queue.sh vip (unvip) <list> <title>, no
// question, and the row moves at once. VIP rows sit at the top of their list in mark order, each with a [VIP] tag, and the
// "builds pause here" line stands under the last of them. The reader marks the items from state/vip-<lane>.json
// (reader/vip.ts). Run: claude plugin test dev/devboard
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { RUNNING, TOOLS_HELD } from './fixtures.ts'
import { queueCuts } from '../hooks/lists.ts'
import { withVips } from '../hooks/reader/vip.ts'

const IN = { in: 'hit-queue' }
const FIRST = RUNNING.queue!.next![0]!.title
const SECOND = RUNNING.queue!.next![1]!.title
const THIRD = RUNNING.queue!.next![2]!.title
const marked = (d: typeof RUNNING, titles: string[]) => ({ ...d, queue: { ...d.queue!, next: withVips(d.queue!.next!, titles) } })
const ran = (calls: { runs: string[][] }, word: string) => calls.runs.filter((argv) => argv.includes(word))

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
