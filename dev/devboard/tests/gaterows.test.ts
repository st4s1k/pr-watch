// The gate's rows (GateRows.tsx; the maintainer, 2026-10-14: "can you make this more structured, so that the controls
// don't move when I change value, it's just wrapped text that changes"): the controls start and end at the same
// columns whatever the value, the switch and the mode, in the gate's row and the resume line's; the words start at one
// column, beside the controls in a wide card, under them from the card's left edge in a narrow one.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { place, type Node } from '../hooks/layout.ts'
import type { Usage } from '../hooks/model.ts'
import { wrapSegs } from '../hooks/text.ts'
import { BUDGET, SHIPPING } from './fixtures.ts'
import { board, must } from './kit.tsx'

const PAUSE: Usage = { ...SHIPPING.usage!, week: 43, pace: '3 % ahead', gate_points: 25 }
const WAITS: Usage = { ...PAUSE, week: 70 }                                        // over the pause line: the go-on in the words

// Where the gate's parts sit in the Usage card's block: the box, the mode's dropdown, the words' first line, the
// resume line's box and words (null where there is none)
function parts(u: Usage, cols: number) {
  const b = board({ ...SHIPPING, usage: u }, cols)
  const block = must(b, 'w-usage')
  const at = (key: string) => place(block, Number(block.props?.width), key)
  const lifted = (key: string) => (k: Node) => [Number(k.props?.left), Number(k.props?.top)]
  const words = at('u-gate-words')
  const resume = at('u-resume-words')
  return { box: lifted('tg-gate-box')(must(b, 'tg-gate-box')), mode: lifted('tb-u-gate-mode')(must(b, 'tb-u-gate-mode')),
    words: words && [words.left, words.top], resume: resume && [resume.left, resume.top] }
}

test("the controls never move: the same columns for 5, 79 and 100, in both modes, on or off; the words start at one column", () => {
  const ways: Usage[] = [5, 25, 50].flatMap((gate_points) => [{ ...WAITS, gate_points }, { ...PAUSE, gate_points }, { ...PAUSE, gate_points, gate_on: false },
    { ...PAUSE, gate_points, gate_resume: false }])
  const budgets: Usage[] = [5, 79, 100].flatMap((gate_budget) => [{ ...BUDGET.usage!, gate_budget }, { ...BUDGET.usage!, gate_budget, gate_on: false }])
  for (const [cols, beside, under, space] of [[100, 37, 0, 1], [140, 0, 1, 1], [110, 0, 1, 0]] as const) {   // wide, narrow, narrowest
    const first = parts(PAUSE, cols)
    const [x, y] = first.box as number[]
    const [left, top] = [x! - 2, y!]                                                // the mark's column, the row's
    expect([cols, first.mode]).toEqual([cols, [left + 2 + 15 + space, top]])        // the dropdown after the box
    expect([cols, first.words]).toEqual([cols, [left + beside, top + under]])
    for (const u of [...ways, ...budgets]) {
      const p = parts(u, cols)
      const row = (n: number[] | null) => n && [n[0], n[1]! - p.box[1]!]           // within the row, wherever it is on the card
      expect([cols, u.gate_points, u.gate_budget, row(p.box), row(p.mode), row(p.words)])
        .toEqual([cols, u.gate_points, u.gate_budget, [x, 0], [first.mode[0], 0], [left + beside, under]])
      const resume = u.gate_on !== false && u.gate_budget == null
      expect([cols, !!p.resume, p.resume?.[0]]).toEqual([cols, resume, resume ? left + beside : undefined])
    }
  }
})

test('the words wrap between words in their column: their colours kept, the numbers and their units whole', () => {
  const segs = [{ t: 'pause 56 % · builds go on about ', c: 'inactive' as const }, { t: 'Thu 06:20', c: 'success' as const },
    { t: ', in about 18 h', c: 'inactive' as const }]
  const lines = wrapSegs(segs, 20)
  expect(lines.map((l) => l.map((s) => s.t).join(''))).toEqual(['pause 56 % · builds', 'go on about Thu', '06:20, in about 18 h'])
  expect(lines[1]).toEqual([{ t: 'go on about ', c: 'inactive' }, { t: 'Thu', c: 'success' }])
  expect(lines[2]?.[0]).toEqual({ t: '06:20', c: 'success' })
  expect(wrapSegs([{ t: 'a ' + 'x'.repeat(12) }], 5).map((l) => l[0]?.t)).toEqual(['a', 'xxxxx', 'xxxxx', 'xx'])   // longer than a line: cut in it
  expect(wrapSegs([], 10)).toEqual([[]])
})
