// The subtasks card: one row per subtask (edge, ▸ key, title, the six-step track, n/6, a dot and a word, the PRs or
// what it waits on), and under an opened one its steps as a small tree, its PRs, its blocker, what is next. Pure.
import type { Step, StepState, Subtask, Tone } from '../model.ts'
import { chipsWidth, detailSegs, prBtn, prDetails, rowId, stateParts } from './prs.ts'
import { STEP_MARK } from './story.ts'
import { card, fit, heading, label, mark, pad, spin, spread, T, tone, widthOf, wrap, type CardNode, type Row, type Seg } from './text.ts'

const SEG: Record<StepState, [string, Tone | null]> = { done: ['━', 'green'], now: ['━', 'blue'], failed: ['━', 'red'], todo: ['─', null] }   // thin, as devboard's

function trackSegs(steps: Step[], w: number): Seg[] {
  const segs: Seg[] = []
  steps.forEach((st, i) => {
    const [ch, c] = SEG[st.state] || SEG.todo
    if (i) segs.push(T(' '))
    segs.push(T(ch.repeat(w), tone(c)))
  })
  return segs
}

// Folded, the heading says how many are in each group, in the story legend's order: "2 merged · 1 running · 4 to do"
const GROUPS = ['needs you', 'running', 'waiting', 'blocked', 'approved', 'merged', 'to do']
export function subtasksCard(subs: Subtask[], w: number, opened: string[], open = true): CardNode {
  if (!open) {
    const n = (g: string) => subs.filter((s) => s.group === g).length
    const counts = GROUPS.filter((g) => n(g)).map((g) => `${n(g)} ${g}`).join(' · ')
    return card('subtasks', [{ key: 'sub-h', segs: spread([T(' '), ...heading('Subtasks', false)], [T(fit(counts, w - 13), { d: true })], w) }])
  }
  const rows: Row[] = []
  const segW = w >= 86 ? 2 : 1
  const trackW = 6 * segW + 5
  const words = subs.map((s) => stateParts(s.state))
  const wordW = Math.min(12, Math.max(...words.map((x) => x[0].length)))
  const detailW = Math.min(18, Math.max(0, ...subs.map((s, i) => ((s.prs || []).length ? chipsWidth(s.prs) : words[i]![1].length))))
  const fixed = 1 + 12 + 2 + trackW + 2 + 3 + 3 + 2 + wordW + 2 + detailW
  const titleW = Math.max(8, w - fixed)
  rows.push({
    key: 'sub-h',
    segs: [T(' '), mark(true), label('Subtask', 12 + titleW), label('Progress', trackW + 8), label('State', 2 + wordW + 2 + detailW)],
  })
  subs.forEach((s, i) => {
    const id = rowId(s)
    const isOpen = opened.includes(id)
    const [word, detail] = words[i]!
    const dot = s.group === 'running' ? spin('spin-' + id) : T('●', tone(s.tone))
    // A key with a row in each of several repos: the repo leads the title
    const part = s.part ? fit(s.part, Math.max(1, titleW - 2)) : ''
    const title = part ? [T(part, { c: 'blue' }), T(' ' + pad(s.title, titleW - part.length - 1), s.group === 'merged' ? { d: true } : {})]
      : [T(pad(s.title, titleW), s.group === 'merged' ? { d: true } : {})]
    rows.push({
      key: 'sub-' + id,
      hover: true,
      segs: [T(s.active ? '▎' : ' ', s.active ? { c: 'blue' } : {}),
        { btn: { key: 'row-' + id, label: (isOpen ? '▾ ' : '▸ ') + s.key, press: 'toggle:' + id, plain: true } },
        T(' '.repeat(Math.max(2, 12 - 2 - s.key.length))),
        ...title, T('  '),
        ...trackSegs(s.steps, segW), T('  '),
        T(`${s.done}/${s.steps.length}`, { d: true }), T('   '),
        dot, T(' '), T(pad(word, wordW), tone(s.tone)), T('  '), ...detailSegs(s, detail, detailW)],
    })
    if (isOpen) rows.push(...stepRows(s, w, 3))
  })
  return card('subtasks', rows)
}

// The opened steps of one subtask: a small tree under its row, then what is next
function stepRows(s: Subtask, cols: number, indent: number): Row[] {
  const rows: Row[] = []
  const room = cols - indent - 4 - 2 - 11
  s.steps.forEach((st, i) => {
    const [m, c] = STEP_MARK[st.state] || STEP_MARK.todo
    const last = i === s.steps.length - 1 && !s.next && !(s.prs || []).length
    const mark = st.state === 'now' && s.group === 'running' ? spin('spin-' + rowId(s) + '-' + st.name) : T(m, tone(c))
    rows.push({
      key: rowId(s) + '-' + st.name,
      segs: [T(' '.repeat(indent)), T(last ? '╰─ ' : '├─ ', { d: true }), mark, T(' '),
        T(pad(st.name, 11), st.state === 'todo' ? { d: true } : {}), T(fit(st.fact, room), { d: true })],
    })
  })
  for (const p of s.prs || []) {
    let state = prDetails(p)
    while (widthOf(state) > cols - indent - 3 - 6 - 12 && state.length > 1) state = state.slice(0, -2)   // the least important detail goes first
    const num = '#' + p.number
    rows.push({
      key: rowId(s) + '-pr-' + p.number,
      segs: spread([T(' '.repeat(indent)), T('├─ ', { d: true }), prBtn(p, rowId(s) + '-'), T(' '.repeat(Math.max(1, 6 - num.length))),
        T(fit((p.follow ? 'follow-up: ' : '') + p.title, cols - indent - 3 - 6 - widthOf(state) - 2), { d: true })], state, cols),
    })
  }
  if (s.blocker) {
    // The blocker in WORK.md's own words, under the steps: up to four lines
    const lines = wrap(s.blocker, room)
    lines.slice(0, 4).forEach((line, i, all) => rows.push({
      key: rowId(s) + '-blocker-' + i,
      segs: [T(' '.repeat(indent)), T(i ? '│  ' : '├─ ', { d: true }), T(i ? ' ' : '!', { c: 'amber' }), T(' '),
        T(pad(i ? '' : 'blocked', 11), { c: 'amber' }), T(i === all.length - 1 && lines.length > 4 ? fit(line + ' …', room) : line, { d: true })],
    }))
  }
  if (s.next) {
    rows.push({
      key: rowId(s) + '-next',
      segs: [T(' '.repeat(indent)), T('╰─ ', { d: true }), T('→ ', { c: 'blue' }), T(pad('next', 11), { d: true }),
        T(fit(s.next, room))],
    })
  }
  return rows
}
