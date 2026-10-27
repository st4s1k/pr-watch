// The Usage card's Day view under its "Day ▾" line, where the terminal draws pictures (WeekChart.tsx picks it): the
// line that walks the days, the day's chart (daychart.ts; any day of the week, DayWho.tsx), the day's hours by who and
// the hours every 3 h under it, the legend, and on today a blank line, then one line on the zig-zag at this week's
// usual pace (zigzag.ts; first the last 3 h's pace, the maintainer, 2026-10-12, to specs/usage-day-accepted.png: "yes
// queue it"; the zig-zag since 2026-10-14) and one on the gate's room for the next
// build (dayroom.ts; the maintainer, 2026-10-13: "the mockup looks fine for now").
import { HOUR, HOUR_MS, type Day, type Turn } from '../dayview.ts'
import { CHART_ROWS } from '../chart.ts'
import { dayPicture, hourPicture } from '../daychart.ts'
import { pressing } from '../gate.ts'
import type { Tone, Usage, WeekSeries } from '../model.ts'
import { dayHm, hm } from '../reader/clock.ts'
import { segsWidth, width as textWidth, type Seg } from '../text.ts'
import { weekTone } from '../usagebar.ts'
import { aboutHours } from '../zigzag.ts'
import { drawing } from '../ui/context.ts'
import { Gap, Line } from '../ui/Line.tsx'
import { dateSays, legendRow, navRow, whoTable } from './DayWho.tsx'

type Mark = { at: number; t: string; c?: Tone; b?: boolean }

// "08    11    14    17   20:45    23    02    05": the hour every 3 h where it starts; the time the next build's room
// comes centred under its ring, in amber, and the time the pace meets the line centred under where it meets it, in the
// week's tone, each in place of the hours it covers; of two times that would touch, the room's
export function hoursRow(day: Day, width: number, tone: Tone): Seg[] {
  const col = (x: number) => Math.round(((x - day.from) / (day.to - day.from)) * width)
  const hours: Mark[] = [0, 3, 6, 9, 12, 15, 18, 21].map((n) => ({ at: col(day.from + n * HOUR), t: hm(new Date(day.start + n * HOUR_MS)).slice(0, 2) }))
  const time = (x: number, ms: number, c: Tone): Mark => ({ at: Math.max(0, Math.min(width - 5, col(x) - 2)), t: hm(new Date(ms)), c, b: true })
  const apart = (a: Mark) => (b: Mark) => a.at + textWidth(a.t) < b.at || a.at > b.at + textWidth(b.t)
  const times: Mark[] = [...(day.ring && day.room?.at != null ? [time(day.ring[0], day.room.at, 'warning')] : []),
    ...(day.cross && day.at != null ? [time(day.cross[0], day.at, tone)] : []),
    ...(day.back && day.turn?.on != null ? [time(day.back[0], day.turn.on, 'success')] : [])]
  const met = times.reduce<Mark[]>((kept, m) => (kept.every(apart(m)) ? [...kept, m] : kept), [])
  const marks = [...hours.filter((m) => met.every(apart(m))), ...met].sort((a, b) => a.at - b.at)
  const segs: Seg[] = []
  let used = 0
  for (const m of marks) {
    if (m.at < used || m.at + textWidth(m.t) > width) continue
    segs.push({ t: ' '.repeat(m.at - used), c: 'inactive' }, { t: m.t, c: m.c || 'inactive', ...(m.b ? { b: true } : {}) })
    used = m.at + textWidth(m.t)
  }
  return [...segs, { t: ' '.repeat(width - used) }]
}

// What the zig-zag says, from the longest way to the shortest; # is the time
const SAYS = {
  pause: ["At this week's usual pace, builds pause at about #.", 'At this pace, builds pause at about #.', 'Builds pause at about #.'],
  out: ["At this week's usual pace, the week runs out at about #.", 'At this pace, the week runs out at about #.', 'The week runs out at about #.'],
  stays: ["At this week's usual pace, builds do not pause before #.", 'At this pace, no pause before #.', 'No pause before #.'],
  lasts: ["At this week's usual pace, the week does not run out before #.", 'At this pace, the week lasts past #.', 'The week lasts past #.'],
  waits: ['Builds wait now: the week is past the pause line.', 'Builds wait now.'],
  held: ['Builds wait now, until the resume line reaches the week.', 'Builds wait for the resume line.', 'Builds wait now.'],
  gone: ['The week has run out.'],
}

// The zig-zag's line, the longest way that fits `room`: when it first meets where builds pause ("At this week's usual
// pace, builds pause at about 20:45.", the time in the week's tone), with the gate off when the week runs out, not within the day
// that nothing happens before its end ("… builds do not pause before 08:00."); past the line already, that builds wait
// and till when
export function paceSays(day: Day, room: number, tone: Tone): Seg[] {
  if (day.turn?.pause != null && !day.over) return turnSays(day, day.turn, room, tone)
  if (day.over && day.turn?.on != null) return waitSays(day, day.turn.on, room)
  const kind = day.over ? (day.held ? 'held' : day.pause ? 'waits' : 'gone') : day.cross ? (day.pause ? 'pause' : 'out') : day.pause ? 'stays' : 'lasts'
  const time = hm(new Date(day.at ?? day.start + 24 * HOUR_MS))
  const said = SAYS[kind].find((w) => textWidth(w.replace('#', time)) <= room) || SAYS[kind][SAYS[kind].length - 1]!
  if (!said.includes('#')) return [{ t: said, c: 'inactive' }]
  const [before = '', after = ''] = said.split('#')
  return [{ t: before, c: 'inactive' }, day.cross ? { t: time, c: tone, b: true } : { t: time, c: 'inactive' }, { t: after, c: 'inactive' }]
}

const grey = (t: string): Seg => ({ t, c: 'inactive' })
// A time the line says: "04:30" within the day, else with its day, "Thu 07:50"
const whenSaid = (day: Day, ms: number) => (ms < day.start + 24 * HOUR_MS && ms >= day.start ? hm(new Date(ms)) : dayHm(new Date(ms)))

// While builds wait now, when they go on and how long till then (the maintainer, 2026-10-14: "a time estimate of how
// long will it take"): "Builds wait now, till about Thu 07:50 (in about 18 h).", the time in green as its ring; the
// longest way that fits `room`
function waitSays(day: Day, on: number, room: number): Seg[] {
  const now = day.start + ((day.used[day.used.length - 1]![0] - day.from) / HOUR) * HOUR_MS
  const time: Seg = { t: whenSaid(day, on), c: 'success', b: true }
  const ways: Seg[][] = [[grey('Builds wait now, till about '), time, grey(' (in ' + aboutHours((on - now) / HOUR_MS) + ').')],
    [grey('Builds wait now, till about '), time, grey('.')], [grey('Builds wait till '), time, grey('.')], [grey('Builds wait now.')]]
  return ways.find((w) => segsWidth(w) <= room) || ways[ways.length - 1]!
}

// How long a build is expected to take: "35 min", "1 h 10 min"
const lasts = (m: number) => (m < 60 ? Math.round(m) + ' min' : Math.floor(m / 60) + ' h' + (Math.round(m % 60) ? ' ' + Math.round(m % 60) + ' min' : ''))

// The zig-zag's next turn in words (the maintainer, 2026-10-14: "relevant details about time ... in day view"): "At this
// week's usual pace, 1.5 % an hour: builds pause about 04:30, wait about 8 h, go on about 12:50.", the pause's time in
// the week's tone, the go-on's in green, each with its day when not within the day; the longest way that fits `room`
function turnSays(day: Day, turn: Turn, room: number, tone: Tone): Seg[] {
  const when = (ms: number) => whenSaid(day, ms)
  const pause: Seg = { t: when(turn.pause!), c: tone, b: true }
  const on: Seg[] = turn.on != null ? [grey(', go on about '), { t: when(turn.on), c: 'success', b: true }] : []
  const wait = turn.wait != null ? ', wait about ' + Math.max(1, Math.round(turn.wait)) + ' h' : ''
  const rate = day.rate != null ? "At this week's usual pace, " + day.rate.toFixed(1) + ' % an hour: builds' : 'Builds'
  const ways: Seg[][] = [[grey(rate + ' pause about '), pause, grey(wait), ...on, grey('.')],
    [grey('At this pace: builds pause about '), pause, grey(wait), ...on, grey('.')],
    [grey('Builds pause about '), pause, ...on, grey('.')], [grey('Builds pause about '), pause, grey('.')]]
  return ways.find((w) => segsWidth(w) <= room) || ways[ways.length - 1]!
}

// The gate's room for the next build (the maintainer, 2026-10-14: "how long is the build estimate and fits under what
// (pause written in yellow)"): "next build fits · about 1.2 % · 35 min · under the pause line" with "next build fits" in
// green, or "next build waits till 03:40 · … · over the pause line" in red with the time in amber (its day when not
// within the day; where the week's last 12 h start when builds go on only then); "pause" in amber; in budget mode
// "under the builds' line" in blue, as their line. The details give by `room`, the minutes first; [] with no room shown
export function roomSays(day: Day, room = 99): Seg[] {
  const r = day.room
  if (!r) return []
  const within = r.at != null && r.at < day.start + 24 * HOUR_MS
  const time = r.at == null ? r.opens : within ? hm(new Date(r.at)) : dayHm(new Date(r.at))
  const head: Seg[] = r.fits ? [{ t: 'next build fits', c: 'success' }]
    : [{ t: 'next build waits' + (time ? ' till ' : ''), c: 'error' }, ...(time ? [{ t: time, c: 'warning' as Tone, b: true }] : [])]
  const line = (parts: string[]): Seg[] => [...head, { t: ' · ' + [...parts, (r.fits ? 'under' : 'over') + ' the '].join(' · '), c: 'inactive' },
    ...(r.budget ? [{ t: "builds' line", c: 'permission' as Tone }] : [{ t: 'pause', c: 'warning' as Tone }, { t: ' line', c: 'inactive' as Tone }])]
  const cost = 'about ' + r.cost.toFixed(1) + ' %'
  const ways = [line(r.minutes != null ? [cost, lasts(r.minutes)] : [cost]), line([cost]), head]
  return ways.find((w) => segsWidth(w) <= room) || head
}

// The Day view's rows: the line that walks the days, the chart, the hours' strip under it (with who used what), the hours,
// the legend; on today a blank line then the zig-zag's and the room's; on any day that day's table
export function dayRows(u: Usage & { series: WeekSeries }, day: Day, width: number, onDay: (ms: number | null) => void) {
  const { el, palette } = drawing()
  const tone = weekTone(u)
  return [
    navRow(u.series, day, width, onDay),
    <el.Image key="day-chart" source={dayPicture(day, palette[tone], palette, width, CHART_ROWS, pressing())} columns={width} rows={CHART_ROWS}
      alt={(day.today ? 'Today: ' : dateSays(day.start) + ': ') + u.week + ' % of the week used'} />,
    ...(day.who ? [<el.Image key="day-hours" source={hourPicture(day, palette, width, 2, pressing())} columns={width} rows={2} alt="The day's hours by who" />] : []),
    <Line key="u-hours" width={width} segs={hoursRow(day, width, tone)} />,
    ...legendRow(day, width),
    ...(day.today ? [<Gap key="u-gap-day" />, <Line key="u-day-pace" width={width} segs={paceSays(day, width, tone)} />,
      ...(day.room ? [<Line key="u-day-room" width={width} segs={roomSays(day, width)} />] : [])] : []),
    ...whoTable(day, width),
  ]
}
