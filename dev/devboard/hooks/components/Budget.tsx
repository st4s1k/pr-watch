// The Usage card's rows under the week in budget mode (the maintainer, 2026-10-14: "will builds still happen the whole week
// alongside with my own use?", then "A" of mockups/usage-builds-budget, the builds' own budget at 40 %; budget.ts):
// "┇ builds 36 % of their 40 % · by now they may use 13 % · gate: Builds' budget ▾ [on] 40 % ▲▼" (┇ and the 13 % in
// blue, as their line), while they wait "builds go on about Fri 13:20, in about 48 h", then "you 23 % · PR Watch 8 % ·
// together 14 % a day · never held" (you: the maintainer's own sessions; PR Watch: its checkouts' sessions; together a
// day at this week's pace; the gate never holds them), under the week's chart "┇ runs out about Fri 18:40 · at this
// week's pace" in red (you and PR Watch at this week's pace, the builds along their line), the calendar and "no pause
// from …" last, a blank line between. Each line gives by width; the gate's box stays, and the mode's dropdown goes on a
// row of its own under it when the row's words leave it no room (modeRow, the pause line's row too).
import { budgetPlan } from '../budget.ts'
import { allowedOf, budgetOf, buildsOf, gateOf, paceMs, usedOf } from '../gate.ts'
import type { Usage } from '../model.ts'
import { fitParts, segsWidth, type ElementSeg, type Seg, type TextSeg } from '../text.ts'
import { Gap, Line } from '../ui/Line.tsx'
import { marksOf } from '../weekmarks.ts'

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })
const bold = (t: string): TextSeg => ({ t, b: true })
const DAY_MS = 24 * 3600 * 1000

// What Usage.tsx hands over: the gate's box, the mode's dropdown (with its "gate: " label or bare), when builds go
// on, the calendar's and the "no pause" line's parts, and whether the week's chart is drawn (its run-out line)
export type BudgetParts = { box: Seg; mode: (labelled: boolean) => ElementSeg; back: Seg[]; calendar: Seg[][]; free: Seg[][]
  charted: boolean }

// A row and whether the mode's dropdown is in it
export type Row = { segs: Seg[]; inline: boolean }

// The first of `ways` that fits `w` (else the last); the first two hold the mode's dropdown, with "gate: " and bare
export function firstOf(w: number, ways: Seg[][]): Row {
  const i = ways.findIndex((x) => segsWidth(x) <= w)
  const at = i < 0 ? ways.length - 1 : i
  return { segs: ways[at]!, inline: at < 2 }
}

// The mode's dropdown on a row of its own under the gate's, when the gate's row had no room for it: "  gate: Pause
// line ▾", bare when narrower
export function modeRow(w: number, mode: (labelled: boolean) => ElementSeg) {
  const labelled = mode(true)
  return [<Line key="u-mode" width={w} segs={[grey('  '), 2 + labelled.columns <= w ? labelled : mode(false)]} />]
}

// "┇ builds 36 % of their 40 % · by now they may use 13 % · gate: Builds' budget ▾ [on] 40 % ▲▼"; off, "┇ builds 36 %
// of their 40 % · gate: Builds' budget ▾ [off] 40 % ▲▼ · builds never pause". The longest way that fits `w`: the
// dropdown only where all the words keep their room, then the words give as the pause line's row's do
export function buildsSegs(u: Usage, w: number, p: Pick<BudgetParts, 'box' | 'mode'>): Row {
  const g = gateOf(u)
  const own = Math.round(buildsOf(u)) + ' %'
  const mark: TextSeg = { t: '┇ ', c: g.on ? 'permission' : 'inactive' }
  const used: Seg[] = [grey('builds '), bold(own), grey(' of their ' + budgetOf(u) + ' % · ')]
  const allowed = allowedOf(u)
  const byNow = (long: boolean): Seg[] => (allowed == null || !g.on ? []
    : [grey(long ? 'by now they may use ' : 'by now '), { t: Math.round(allowed) + ' %', c: 'permission' }, grey(' · ')])
  // the box, after the dropdown with its label (2), bare (1) or none (0); off, the words after it
  const end = (drop: 0 | 1 | 2, tail = ''): Seg[] => [...(drop ? [p.mode(drop === 2), grey(' ')] : []), p.box, ...(tail ? [grey(tail)] : [])]
  const full = [mark, ...used, ...byNow(true)]
  return firstOf(w, g.on
    ? [[...full, ...end(2)], [...full, ...end(1)], [...full, ...end(0)], [mark, ...used, ...byNow(false), ...end(0)],
      [mark, ...used, ...end(0)], [mark, grey('builds '), bold(own), grey(' · '), ...end(0)], [mark, ...end(0)]]
    : [[...full, ...end(2, '· builds never pause')], [...full, ...end(1, '· builds never pause')],
      [...full, ...end(0, '· builds never pause')], [...full, ...end(0, '· never pause')], [...full, ...end(0)], [mark, ...end(0)]])
}

// "you 23 % · PR Watch 8 % · together 14 % a day · never held", two spaces in under the builds' ┇: you are the week
// less the builds and PR Watch (PR Watch with the week's hours read, else "you and PR Watch"); together a day since the
// pace line starts. The numbers bold
function shareParts(u: Usage): Seg[][] {
  const week = u.series?.points.at(-1)?.[1] ?? usedOf(u)
  const rest = Math.max(0, week - buildsOf(u))
  const l = paceMs(u)
  const days = l ? (l.now - l.from) / DAY_MS : u.calendar != null ? (u.calendar * 7) / 100 : 0
  const prwatch = u.series?.prwatch
  const you: Seg[] = prwatch != null ? [grey('  you '), bold(Math.round(Math.max(0, rest - prwatch)) + ' %')]
    : [grey('  you and PR Watch '), bold(Math.round(rest) + ' %')]
  return [you, ...(prwatch != null ? [[grey('PR Watch '), bold(Math.round(prwatch) + ' %')]] : []),
    ...(days > 0 ? [[grey('together '), bold(Math.round(rest / days) + ' % a day')]] : []), [grey('never held')]]
}

// "┇ runs out about Fri 18:40 · at this week's pace", red; none when the week does not run out before the reset
function outParts(u: Usage): Seg[][] {
  const out = u.series && budgetPlan(u.series, u) ? marksOf(u.series, u).find((m) => m.kind === 'out') : null
  return out ? [[{ t: '┇ ', c: 'error' }, { t: 'runs out', c: 'error' }, grey(' about '), { t: out.time, c: 'error' }],
    [grey("at this week's pace")]] : []
}

// The rows under the week's own rows, in budget mode
export function budgetRows(u: Usage, w: number, p: BudgetParts) {
  const line = (key: string, parts: Seg[][]) => (parts.some((x) => x.length) ? [<Gap key={'u-gap-' + key} />,
    <Line key={'u-' + key} width={w} segs={fitParts(parts, w)} />] : [])
  const gate = buildsSegs(u, w, p)
  return [
    <Line key="u-gate" width={w} segs={gate.segs} />,
    ...(gate.inline ? [] : modeRow(w, p.mode)),
    ...(p.back.length ? [<Line key="u-back" width={w} segs={p.back} />] : []),
    ...line('share', shareParts(u)),
    ...(p.charted ? line('out', outParts(u)) : []),
    ...line('cal', p.calendar),
    ...line('free', p.free),
  ]
}
