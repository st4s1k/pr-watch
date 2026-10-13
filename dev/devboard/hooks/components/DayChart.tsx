// The Usage card's Day view under its "Day ▾" line, where the terminal draws pictures (WeekChart.tsx picks it): the
// day's chart (daychart.ts), the hours every 3 h under it, a blank line, then one line on the zig-zag at this week's
// usual pace (zigzag.ts; first the last 3 h's pace, the maintainer, 2026-10-12, to specs/usage-day-accepted.png: "yes
// queue it"; the zig-zag since 2026-10-14) and one on the gate's room for the next
// build (dayroom.ts; the maintainer, 2026-10-13: "the mockup looks fine for now").
import { HOUR, HOUR_MS, type Day } from '../dayview.ts'
import { CHART_ROWS } from '../chart.ts'
import { dayPicture } from '../daychart.ts'
import type { Tone, Usage } from '../model.ts'
import { dayHm, hm } from '../reader/clock.ts'
import { width as textWidth, type Seg } from '../text.ts'
import { weekTone } from '../usagebar.ts'
import { drawing } from '../ui/context.ts'
import { Gap, Line } from '../ui/Line.tsx'

type Mark = { at: number; t: string; c?: Tone; b?: boolean }

// "08    11    14    17   20:45    23    02    05": the hour every 3 h where it starts; the time the next build's room
// comes centred under its ring, in amber, and the time the pace meets the line centred under where it meets it, in the
// week's tone, each in place of the hours it covers; of two times that would touch, the room's
export function hoursRow(day: Day, width: number, tone: Tone): Seg[] {
  const col = (x: number) => Math.round(((x - day.from) / (day.to - day.from)) * width)
  const hours: Mark[] = [0, 3, 6, 9, 12, 15, 18, 21].map((h) => ({ at: col(day.from + h * HOUR), t: hm(new Date(day.start + h * HOUR_MS)).slice(0, 2) }))
  const time = (x: number, ms: number, c: Tone): Mark => ({ at: Math.max(0, Math.min(width - 5, col(x) - 2)), t: hm(new Date(ms)), c, b: true })
  const apart = (a: Mark) => (b: Mark) => a.at + textWidth(a.t) < b.at || a.at > b.at + textWidth(b.t)
  const times: Mark[] = [...(day.ring && day.room?.at != null ? [time(day.ring[0], day.room.at, 'warning')] : []),
    ...(day.cross && day.at != null ? [time(day.cross[0], day.at, tone)] : [])]
  const met = times.reduce<Mark[]>((kept, m) => (kept.every(apart(m)) ? [...kept, m] : kept), [])
  const marks = [...hours.filter((h) => met.every(apart(h))), ...met].sort((a, b) => a.at - b.at)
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
export function paceSays(day: Day, room: number, tone: Tone): Seg[] {
  const kind = day.over ? (day.held ? 'held' : day.pause ? 'waits' : 'gone') : day.cross ? (day.pause ? 'pause' : 'out') : day.pause ? 'stays' : 'lasts'
  const time = hm(new Date(day.at ?? day.start + 24 * HOUR_MS))
  const said = SAYS[kind].find((w) => textWidth(w.replace('#', time)) <= room) || SAYS[kind][SAYS[kind].length - 1]!
  if (!said.includes('#')) return [{ t: said, c: 'inactive' }]
  const [before = '', after = ''] = said.split('#')
  return [{ t: before, c: 'inactive' }, day.cross ? { t: time, c: tone, b: true } : { t: time, c: 'inactive' }, { t: after, c: 'inactive' }]
}

// The gate's room for the next build: "next build fits" in green, or "next build waits till 03:40" in red with the
// time in amber (its day when not within the day; where the week's last 12 h start when builds go on only then); []
// with no room shown
export function roomSays(day: Day): Seg[] {
  const r = day.room
  if (!r) return []
  if (r.fits) return [{ t: 'next build fits', c: 'success' }]
  const within = r.at != null && r.at < day.start + 24 * HOUR_MS
  const time = r.at == null ? r.opens : within ? hm(new Date(r.at)) : dayHm(new Date(r.at))
  return [{ t: 'next build waits' + (time ? ' till ' : ''), c: 'error' }, ...(time ? [{ t: time, c: 'warning' as Tone, b: true }] : [])]
}

export function dayRows(u: Usage, day: Day, width: number) {
  const { el, palette } = drawing()
  const tone = weekTone(u)
  return [
    <el.Image key="day-chart" source={dayPicture(day, palette[tone], palette, width, CHART_ROWS)} columns={width} rows={CHART_ROWS}
      alt={'Today: ' + u.week + ' % of the week used'} />,
    <Line key="u-hours" width={width} segs={hoursRow(day, width, tone)} />,
    <Gap key="u-gap-day" />,
    <Line key="u-day-pace" width={width} segs={paceSays(day, width, tone)} />,
    ...(day.room ? [<Line key="u-day-room" width={width} segs={roomSays(day)} />] : []),
  ]
}
