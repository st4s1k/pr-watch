// The week as a chart, where the terminal draws pictures (terminal.ts; specs/board-ghostty.md): Monday to Monday,
// what is used so far as a line and the area under it in the week's tone, the calendar as a grey diagonal, where
// builds pause (the calendar plus the gate's points) as an amber dashed line up to the week's last 12 h, where they go
// on after a wait (the resume line, the gap under it) as a green one, a dot at now;
// where the week runs out if builds use all the gate allows, a thin red dashed upright as the Day view's, and where the calendar catches up
// with the week used now, a thin dashed line across to it and up, in the text's white (the maintainer, 2026-10-14:
// "make the calendar catches up thin as the vertical lines, same style", then "try making it white"), a ring where they meet
// (weekmarks.ts), and
// the zig-zag that leads to where it runs out, dotted in the week's tone (zigzag.ts), but not where it rides the pause
// line (with no gap or the resume line off: the amber line is that part); while builds wait now, its flat
// part from the dot to where they go on thin, dashed and green, a green ring there and a green upright (the maintainer,
// 2026-10-14: "will there be a thin green line from the usage line dot to the resume line?"); each day from
// midnight. No words in it: the days' names are a text row under it, the marks' times rows above. Pure, no $.
import type { ImageSource } from 'claude-code'
import { keeper, scale, sizeOf, type At } from './chart.ts'
import { gateOf, resumeOf } from './gate.ts'
import type { Usage, WeekSeries } from './model.ts'
import { mix, type Palette, type Rgb } from './palette.ts'
import { base64 } from './base64.ts'
import { across, area, canvas, dot, line, polyline, ring, upright } from './pixels.ts'
import { weekTone } from './usagebar.ts'
import { marksOf, midnights } from './weekmarks.ts'
import { rides, zigzag } from './zigzag.ts'

// Where builds pause, from where the pace line starts up to the week's last 12 h (nothing pauses there) or to 100 %;
// null with the gate off
export const pauseLine = (s: WeekSeries, u: Usage) => gateLine(s, u, u.gate_points)
// Where builds go on after a wait (the resume line, `gap` under it), the same way; none without a gap or switched off
export const resumeLine = (s: WeekSeries, u: Usage) => (resumeOf(u) < u.gate_points ? gateLine(s, u, resumeOf(u)) : null)

function gateLine(s: WeekSeries, u: Usage, points: number): [At, At] | null {
  if (!gateOf(u).on || points >= 100) return null
  const end = Math.min(s.opens, s.from + ((100 - points) / 100) * (100 - s.from))
  return end > s.from ? [[s.from, points], [end, points + ((end - s.from) / (100 - s.from)) * 100]] : null
}

// The chart's pixels, `columns` by `rows` cells
export function weekPixels(s: WeekSeries, u: Usage, p: Palette, columns: number, rows: number) {
  const { width, height } = sizeOf(columns, rows)
  const cv = canvas(width, height)
  const at = scale(width, height, [0, 100], [0, 100])
  const tone = p[weekTone(u)]
  for (const x of midnights(s) ?? [1, 2, 3, 4, 5, 6].map((d) => (d / 7) * 100)) line(cv, at([x, 0]), at([x, 100]), p.track)   // each day's start
  const used = s.points.map(at)
  area(cv, used, at([0, 0])[1], tone, 0.25)
  const grey = mix(p.track, p.tick, 0.45)
  line(cv, at([s.from, 0]), at([100, 100]), grey, 2)                                                 // the calendar
  const pause = pauseLine(s, u)
  if (pause) line(cv, at(pause[0]), at(pause[1]), p.warning, 2, 8)
  const resume = resumeLine(s, u)
  if (resume) line(cv, at(resume[0]), at(resume[1]), p.success, 2, 8)
  const now = used[used.length - 1]
  const z = zigzag(s, u)
  const zig = z?.path ?? []
  const back = z?.back ? at(z.back) : null                                           // builds wait now: its flat part is the green one
  for (let i = back ? 2 : 1; i < zig.length; i++) {                                  // the zig-zag, as the Day view's: none on the pause line
    if (!rides(pause, zig[i - 1]!, zig[i]!)) line(cv, at(zig[i - 1]!), at(zig[i]!), tone, 2, 3)
  }
  const drop = (x: number, c: Rgb) => upright(cv, at([x, 0])[0], at([x, 100])[1], at([x, 0])[1], c, 0.6, 3)   // as the Day view's
  for (const m of marksOf(s, u)) {
    if (m.kind === 'out') drop(m.x, p.error)
    else if (now) {                                    // across from the dot at its height: the catch-up's from where the green one ends
      const [c, from] = m.kind === 'back' ? [p.success, now[0]] : [p.tick, Math.max(now[0], back?.[0] ?? 0)]
      const meet = at([m.x, s.points[s.points.length - 1]![1]])
      across(cv, now[1], from, meet[0], m.kind === 'back' ? p.warning : c, 0.6, 3)   // the wait in amber: the pause's time (the
      // maintainer, 2026-10-14: "it should be red I think, logically, or yellow, communicating pause time"); its ring green: go on
      drop(m.x, c)
      ring(cv, meet, 5, 2, c)
    }
  }
  polyline(cv, used, tone, 3)
  if (now) dot(cv, now, 5, tone)
  return { rgba: base64(cv.px), width, height }
}

const kept = keeper()

// The chart as an Image's source, drawn again only when a number in it changed (chart.ts)
export const weekPicture = (s: WeekSeries, u: Usage, p: Palette, columns: number, rows: number, still = false): ImageSource =>
  kept([s, weekTone(u), pauseLine(s, u), resumeLine(s, u), !!u.gate_held, p, columns, rows], () => weekPixels(s, u, p, columns, rows), still)
