// The Day view's words about who used the day (the maintainer, 2026-10-21, mockups/usage-modes panels 6 and 7): the line
// that walks the days, "‹ Mon  Tue 20 Oct, 07:00 to 07:00  Wed ›  back to the week" (no ‹ on the week's first day, no ›
// on today), the legend of the three colours under the hours, and that day's table: who used how much, and the most in
// an hour, then what the week allowed that day and, in budget mode, the builds against their line.
import { tenth } from '../gate.ts'
import { offered, type Day } from '../dayview.ts'
import { hex } from '../palette.ts'
import { fitParts, pad, segsWidth, type Seg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Gap, Line } from '../ui/Line.tsx'
import { Words } from '../ui/Words.tsx'
import type { WeekSeries } from '../model.ts'

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat']
const grey = (t: string): Seg => ({ t, c: 'inactive' })
const percent = (n: number) => tenth(n) + ' %'

// "Tue", and "Tue 20 Oct", of a day's first hour in ms
export const weekday = (ms: number) => WEEKDAYS[new Date(ms).getDay()]!
export const dateSays = (ms: number) => `${weekday(ms)} ${new Date(ms).getDate()} ${MONTHS[new Date(ms).getMonth()]}`

// A day's use and against its share: "18.6 %" and "3.8 % over the 14.8 % allowed" ("under", green, when below it), over amber
export function usedSays(day: Day): { used: number; against: Seg[] } {
  const [used, allowed] = [day.used[day.used.length - 1]![1], day.allowed[1][1]]
  const diff = used - allowed
  return { used, against: [{ t: tenth(Math.abs(diff)) + ' % ' + (diff > 0 ? 'over' : 'under'), c: diff > 0 ? 'warning' : 'success' }, grey(' the ' + tenth(allowed) + ' % allowed')] }
}

// A plain button in a line, `label` wide
function step(key: string, label: string, onPress: () => void): Seg {
  const { Button } = drawing().el
  return { element: <Button key={key} plain label={label} onPress={onPress}><Words seg={{ t: label, c: 'permission' }} /></Button>, columns: [...label].length }
}

// "‹ Mon  Tue 20 Oct, 07:00 to 07:00  Wed ›  back to the week", in the shortest way that fits `width`: the times, then
// the neighbours' names, then the last words, go
export function navRow(s: WeekSeries, day: Day, width: number, onDay: (ms: number | null) => void) {
  const days = offered(s)
  const at = days.findIndex((d) => d.start === day.start)
  const [before, after] = [days[at - 1], days[at + 1]]
  const hour = new Date(day.start).toTimeString().slice(0, 5)
  const ways = [{ title: `${dateSays(day.start)}, ${hour} to ${hour}`, names: true, week: 'back to the week' },
    { title: dateSays(day.start), names: true, week: 'back to the week' }, { title: dateSays(day.start), names: false, week: 'week' }]
  const build = (w: (typeof ways)[number]): Seg[] => [
    ...(before ? [step('u-day-prev', w.names ? `‹ ${weekday(before.start)}` : '‹', () => onDay(before.start)), grey('  ')] : []),
    { t: w.title, b: true },
    ...(after ? [grey('  '), step('u-day-next', w.names ? `${weekday(after.start)} ›` : '›', () => onDay(after.start))] : []),
    grey('  '), step('u-day-week', w.week, () => onDay(null))]
  const segs = ways.map(build).find((w) => segsWidth(w) <= width) ?? build(ways[ways.length - 1]!)
  return <Line key="u-day-nav" width={width} segs={segs} />
}

// "▌ builds 4.4 %  ▌ PR Watch 7.2 %  ▌ your sessions 7.0 %  that day", the last given up by width
export function legendRow(day: Day, width: number) {
  const { palette: p } = drawing()
  const total = day.who?.total
  if (!total) return []
  const one = (name: string, c: keyof typeof p, n: number): Seg[] => [{ t: '▌ ', c: hex(p[c]) }, { t: name + ' ' + percent(n) }]
  const parts = [one('builds', 'builds', total.builds), one('PR Watch', 'prwatch', total.prwatch), one('your sessions', 'sessions', total.sessions), [grey('that day')]]
  return [<Line key="u-day-legend" width={width} segs={fitParts(parts, width, '  ')} />]
}

// That day's table: "that day", "an hour at most" for builds, your sessions, PR Watch and all; the week's share for the day
// and how many days are left; the builds against their line in budget mode
export function whoTable(day: Day, width: number) {
  const { palette: p } = drawing()
  const who = day.who
  if (!who) return []
  const [col, num] = [16, 9]
  const rows: [string, keyof typeof p | null, number, number][] = [['builds', 'builds', who.total.builds, who.most.builds],
    ['your sessions', 'sessions', who.total.sessions, who.most.sessions], ['PR Watch', 'prwatch', who.total.prwatch, who.most.prwatch],
    ['all', null, who.total.all, who.most.all]]
  const cell = (n: number) => pad(percent(n), num)
  const left = 100 - day.base
  const days = Math.round((100 - day.from) / (day.to - day.from))
  const allowed = day.allowed[1][1]
  const own = day.builds?.line.at(-1)?.at(-1)?.[1]
  const lines: Seg[][] = [[grey(pad('', col) + pad('that day', num) + 'an hour at most')],
    ...rows.map(([name, c, total, most]): Seg[] => [c ? { t: '▌ ', c: hex(p[c]) } : { t: '  ' }, { t: pad(name, col - 2) }, { t: cell(total), b: true }, { t: cell(most) }]),
    fitParts([[grey('the week allowed '), { t: percent(allowed), b: true }, grey(' that day')], [grey(`${percent(left)} left over ${days} days`)]], width, ': '),
    ...(day.builds && own != null ? [[grey('builds ' + (day.builds.used.at(-1)![1] <= own ? 'stayed under' : 'went over') + ' their line: '),
      { t: percent(day.builds.used.at(-1)![1]), b: true }, grey(' of ' + percent(own))]] : [])]
  return [<Gap key="u-gap-who" />, ...lines.map((segs, i) => <Line key={'u-day-who-' + i} width={width} segs={segs} />)]
}
