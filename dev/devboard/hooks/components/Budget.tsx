// The Usage card's rows under the week in budget mode (the maintainer, 2026-10-14: "will builds still happen the whole week
// alongside with my own use?", then "A" of mockups/usage-builds-budget, the builds' own budget at 40 %; budget.ts).
// The gate in three rows, the setting, the state, then the time (the maintainer, 2026-10-14: "this is a bit confusing",
// then "yes and fold in"): "┇ Builds' budget ▾ [on] 40 % ▲▼ · of the week, spread evenly" (┇ blue, as their line),
// "builds used 37 % · their share by now: 13 % · 24 % over it" (the over red, "13 % under it" green), while they wait
// "builds go on about Sun 20:00, in about 101 h, when their share reaches 38 %" (the next build's time, dayroom.ts
// nextOn). Then "your sessions 23 % · PR Watch 8 % · together 14 % a day · the gate never stops these" ("I also don't
// understand this" to "you … never held"; PR Watch: its checkouts' sessions; together a day at this week's pace),
// under the week's chart "┇ runs out about Fri 18:40 · at this week's pace" in red (you and PR Watch at this week's
// pace, the builds along their line), the calendar and "no pause from …" last, a blank line between. Each row gives by
// width, the most needed part kept longest, and never wraps; the gate's box stays, and the mode's dropdown goes on a
// row of its own under it when the row has no room for it (modeRow, the pause line's row too).
import { budgetPlan } from '../budget.ts'
import { allowedOf, buildsOf, gateOf, paceMs, usedOf } from '../gate.ts'
import type { Usage } from '../model.ts'
import { fitParts, segsWidth, type ElementSeg, type Seg, type TextSeg } from '../text.ts'
import { Gap, Line } from '../ui/Line.tsx'
import { marksOf } from '../weekmarks.ts'
import { aboutHours } from '../zigzag.ts'

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })
const bold = (t: string): TextSeg => ({ t, b: true })
const DAY_MS = 24 * 3600 * 1000

// When builds go on, as Usage.tsx reads it (weekmarks.ts goesOn, else usage.py's time): its time, the hours till then
// (null when not known), their line there (`share`) or that only the week's last 12 h let them (`free`)
export type GoOn = { time: string; hours: number | null; share: number | null; free: boolean }

// What Usage.tsx hands over: the gate's box, the mode's dropdown (with its "gate: " label or bare), when builds go
// on, the calendar's and the "no pause" line's parts, and whether the week's chart is drawn (its run-out line)
export type BudgetParts = { box: Seg; mode: (labelled: boolean) => ElementSeg; goOn: GoOn | null; calendar: Seg[][]; free: Seg[][]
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

// The first of the ways a row may say itself that fits `w`, else the last
const firstFit = (w: number, ways: Seg[][]) => ways.find((x) => segsWidth(x) <= w) || ways[ways.length - 1]!
// Parts joined with " · "
const joined = (parts: Seg[][]) => parts.flatMap((p, i) => (i ? [grey(' · '), ...p] : p))

// Row 1, the setting: "┇ Builds' budget ▾ [on] 40 % ▲▼ · of the week, spread evenly"; off, "… [off] 40 % ▲▼ · builds
// never pause". The words give first, then the dropdown to a row of its own; the box stays
export function settingSegs(u: Usage, w: number, p: Pick<BudgetParts, 'box' | 'mode'>): Row {
  const on = gateOf(u).on
  const mark: TextSeg = { t: '┇ ', c: on ? 'permission' : 'inactive' }
  const head = [mark, p.mode(false), grey(' '), p.box]
  const tails = on ? ['· of the week, spread evenly'] : ['· builds never pause', '· never pause']
  const fit = [...tails.map((t) => [...head, grey(t)]), head].find((x) => segsWidth(x) <= w)
  return fit ? { segs: fit, inline: true } : { segs: [mark, p.box], inline: false }
}

// "24 % over it" red, "13 % under it" green, by the whole numbers the row shows; "just over it" where both show the same
function sideOf(own: number, allowed: number): Seg[] {
  const [over, n] = [own > allowed, Math.abs(Math.round(own) - Math.round(allowed))]
  const [c, word] = over ? (['error', 'over it'] as const) : (['success', 'under it'] as const)
  return n ? [{ t: n + ' %', c, b: true }, { t: ' ' + word, c }] : [{ t: 'just ' + word, c }]
}

// Row 2, the state: "builds used 37 % · their share by now: 13 % · 24 % over it", the numbers bold, their share's blue
// as their line. Their share gives first, then the over or under; off, their use alone
export function stateSegs(u: Usage, w: number): Seg[] {
  const [own, allowed] = [buildsOf(u), allowedOf(u)]
  const used: Seg[] = [grey('builds used '), bold(Math.round(own) + ' %')]
  if (allowed == null || !gateOf(u).on) return used
  const share: Seg[] = [grey('their share by now: '), { t: Math.round(allowed) + ' %', c: 'permission', b: true }]
  return firstFit(w, [joined([used, share, sideOf(own, allowed)]), joined([used, sideOf(own, allowed)]), used])
}

// Row 3, while they wait: "builds go on about Sun 20:00, in about 101 h, when their share reaches 38 %", the time green;
// where only the week's last 12 h let them, ", when the week's last 12 h start". The why gives first, then the hours
export function goOnSegs(g: GoOn, w: number): Seg[] {
  const [said, time] = [grey('builds go on about '), { t: g.time, c: 'success' as const }]
  const hours = g.hours != null ? ', in ' + aboutHours(g.hours) : ''
  const why = g.free ? ", when the week's last 12 h start" : g.share != null ? ', when their share reaches ' + Math.round(g.share) + ' %' : ''
  return firstFit(w, [[said, time, grey(hours + why)], [said, time, grey(hours)], [said, time], [grey('go on about '), time]])
}

// "your sessions 23 % · PR Watch 8 % · together 14 % a day · the gate never stops these", two spaces in under the
// builds' ┇: your sessions are the week less the builds and PR Watch (PR Watch with the week's hours read, else "your
// sessions and PR Watch"); together a day since the pace line starts. The numbers bold; the last part gives first
function shareParts(u: Usage): Seg[][] {
  const week = u.series?.points.at(-1)?.[1] ?? usedOf(u)
  const rest = Math.max(0, week - buildsOf(u))
  const l = paceMs(u)
  const days = l ? (l.now - l.from) / DAY_MS : u.calendar != null ? (u.calendar * 7) / 100 : 0
  const prwatch = u.series?.prwatch
  const you: Seg[] = prwatch != null ? [grey('  your sessions '), bold(Math.round(Math.max(0, rest - prwatch)) + ' %')]
    : [grey('  your sessions and PR Watch '), bold(Math.round(rest) + ' %')]
  return [you, ...(prwatch != null ? [[grey('PR Watch '), bold(Math.round(prwatch) + ' %')]] : []),
    ...(days > 0 ? [[grey('together '), bold(Math.round(rest / days) + ' % a day')]] : []), [grey('the gate never stops these')]]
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
  const gate = settingSegs(u, w, p)
  return [
    <Line key="u-gate" width={w} segs={gate.segs} />,
    ...(gate.inline ? [] : modeRow(w, p.mode)),
    <Line key="u-state" width={w} segs={stateSegs(u, w)} />,
    ...(p.goOn ? [<Line key="u-back" width={w} segs={goOnSegs(p.goOn, w)} />] : []),
    ...line('share', shareParts(u)),
    ...(p.charted ? line('out', outParts(u)) : []),
    ...line('cal', p.calendar),
    ...line('free', p.free),
  ]
}
