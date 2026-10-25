// The API credit's spending on the Usage card (hooks/creditweek.ts has the numbers; the maintainer, 2026-10-24: "gotta
// visualize cloud or api usage in chart somehow", mockup B): under the week chart a thin row of blue $ bars on the
// chart's time axis, "$ an hour, tallest $2.10" and "API credit  $12.40 this week · $40.10 since on · Billing ↗"; on the
// one-row bar a CREDIT row, one block a day, then the same words. Nothing while the switch is off and nothing was
// spent this week.
import { creditPicture } from '../creditchart.ts'
import { money } from '../apicredit.ts'
import { creditParts, dayBlocks, daysOf, hoursOf, shows, weekStartOf } from '../creditweek.ts'
import type { ApiCredit, Usage } from '../model.ts'
import { fitParts, pad, segsWidth, type Seg, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Gap, Line } from '../ui/Line.tsx'
import { BoardLine } from '../ui/layers.tsx'

// The switch and its record, as Board gives them
export type CreditIn = { on: boolean; c: ApiCredit | undefined }

// What to draw: the record and the week's start, or null when nothing is shown
function shown(u: Usage, credit: CreditIn | undefined): { c: ApiCredit; start: number } | null {
  const start = weekStartOf(u)
  return credit && start != null && shows(credit.on, credit.c, start) ? { c: credit.c, start } : null
}

// The bars' row for the chart's own picture: between the chart and the days' names; none when no hour had spending
export function creditBars(u: Usage, credit: CreditIn | undefined, width: number) {
  const { el, palette } = drawing()
  const w = shown(u, credit)
  const hours = w ? hoursOf(w.c, w.start) : []
  return hours.length ? [<el.Image key="credit-chart" source={creditPicture(hours, palette, width)} columns={width} rows={1}
    alt="API credit: $ an hour" />] : []
}

// The words' line: "API credit  $12.40 this week · $40.10 since on · Billing ↗", the last parts given up by width
const wordsLine = (w: { c: ApiCredit; start: number }, width: number) =>
  <Line key="u-credit" width={width} segs={fitParts(creditParts(w.c, w.start), width)} />

// What goes under the days' names: "$ an hour, tallest $2.10" (none when no hour had spending), a blank row, the words
export function creditRows(u: Usage, credit: CreditIn | undefined, width: number) {
  const w = shown(u, credit)
  if (!w) return []
  const tallest = Math.max(...hoursOf(w.c, w.start).map((h) => h.usd), 0)
  const scale: TextSeg = { t: '$ an hour, tallest ' + money(tallest), c: 'inactive' }
  return [...(tallest > 0 ? [<Line key="u-credit-scale" width={width} segs={[scale]} />] : []), <Gap key="u-gap-credit" />, wordsLine(w, width)]
}

// Only the words, for the Day view
export function creditWordsRow(u: Usage, credit: CreditIn | undefined, width: number) {
  const w = shown(u, credit)
  return w ? [<Gap key="u-gap-credit" />, wordsLine(w, width)] : []
}

// The bar's row: "CREDIT  █▁▁▁▁▁▁  API credit  $12.40 this week · …", one block a day, Monday to Sunday; the words' last parts
// given up by width
function barSegs({ c, start }: { c: ApiCredit; start: number }, width: number): Seg[] {
  const head: TextSeg[] = [{ t: pad('CREDIT', 8), d: true, b: true }, { t: dayBlocks(daysOf(c, start)) + '  ', c: 'permission' }]
  return [...head, ...fitParts(creditParts(c, start), width - segsWidth(head))]
}

// In the Usage card, where the week is the one-row bar: a blank row, then the bar's row
export function creditBarRow(u: Usage, credit: CreditIn | undefined, width: number) {
  const w = shown(u, credit)
  return w ? [<Gap key="u-gap-credit" />, <Line key="u-credit" width={width} segs={barSegs(w, width)} />] : []
}

// Under USAGE on the calm one-row board
export function CreditLine({ usage, credit, on, width }: { usage: Usage; credit: ApiCredit | undefined; on: boolean; width: number }) {
  const w = shown(usage, { on, c: credit })
  return w ? <BoardLine key="credit" width={width} segs={barSegs(w, width)} /> : null
}
