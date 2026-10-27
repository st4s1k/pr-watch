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
// midnight. The pause and resume lines are curves (curve.ts), the builds' line in auto one too and in auto (daily) a piece for
// each recalculation. No words in it: the days' names are a text row under it, the marks' times rows above. In budget mode
// (budget.ts; mockups/usage-builds-budget "A") no pause, resume, catch-up or zig-zag: the builds' own use as a blue
// line, their budget line blue and dashed, the week from now dotted in its tone (you and PR Watch at this week's pace,
// the builds along their line) to the red upright where it runs out; while builds wait, a thin amber line from their
// dot to a green ring and upright where their line reaches them. In both, where builds stop for the share you keep
// (gate.ts keepLine) as a thin red dashed staircase across the week: one step up at each work day's end (keepsteps.ts). Pure, no $.
import type { ImageSource } from 'claude-code'
import { budgetPlan, type Plan } from './budget.ts'
import { keeper, scale, sizeOf, type At } from './chart.ts'
import { curveKey, shapeOf, pauseY, firstX } from './curve.ts'
import { gateOf, keepLine, ownMode, resumeOf } from './gate.ts'
import { keepSteps } from './keepsteps.ts'
import type { Usage, WeekSeries } from './model.ts'
import { mix, type Palette, type Rgb } from './palette.ts'
import { base64 } from './base64.ts'
import { across, area, block, canvas, dashed, dot, line, polyline, ring, upright, type Canvas, type Point } from './pixels.ts'
import { weekTone } from './usagebar.ts'
import { marksOf, midnights } from './weekmarks.ts'
import { rides, zigzag } from './zigzag.ts'

// Where builds pause, from where the pace line starts up to the week's last 12 h (nothing pauses there) or to 100 %: the
// pause curve (curve.ts) as a path of points STEP apart; null with the gate off, or in budget mode
export const pauseLine = (s: WeekSeries, u: Usage) => gateLine(s, u, 0)
// Where builds go on after a wait (the resume line, `gap` under it), the same way; none without a gap or switched off
export const resumeLine = (s: WeekSeries, u: Usage) => (resumeOf(u) < u.gate_points ? gateLine(s, u, u.gate_points - resumeOf(u)) : null)

const STEP = 0.5                                       // x, in % of the week's time, between a curve's points

function gateLine(s: WeekSeries, u: Usage, drop: number): At[] | null {
  if (!gateOf(u).on || ownMode(u) || u.gate_points >= 100) return null
  const sh = shapeOf(u)
  const y = (x: number) => pauseY(sh, s.from, x, drop)
  const end = Math.min(s.opens, firstX((x) => y(x) >= 100, s.from, 100) ?? 100)
  if (end <= s.from) return null
  const path: At[] = []
  for (let x = s.from; x < end; x += STEP) path.push([x, y(x)])
  return [...path, [end, y(end)]]
}

type Draw = { cv: Canvas; at: (a: At) => Point; p: Palette; tone: Rgb; drop: (x: number, c: Rgb) => void }

// The pause line's mode: the pause and resume lines, the zig-zag, the run-out, the catch-up and the go-on
function gateMarks({ cv, at, p, tone, drop }: Draw, s: WeekSeries, u: Usage, now: Point | undefined) {
  const pause = pauseLine(s, u)
  if (pause) dashed(cv, pause.map(at), p.warning, 2, 8)
  const resume = resumeLine(s, u)
  if (resume) dashed(cv, resume.map(at), p.success, 2, 8)
  const z = zigzag(s, u)
  const zig = z?.path ?? []
  const back = z?.back ? at(z.back) : null                                           // builds wait now: its flat part is the green one
  for (let i = back ? 2 : 1; i < zig.length; i++) {                                  // the zig-zag, as the Day view's: none on the pause line
    if (!rides(pause, zig[i - 1]!, zig[i]!)) line(cv, at(zig[i - 1]!), at(zig[i]!), tone, 2, 3)
  }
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
}

// Budget mode: the builds' line, the week from now to where it runs out, the builds' wait to where they go on, and
// their own use with its dot (the maintainer, 2026-10-14: "A")
function budgetMarks({ cv, at, p, tone, drop }: Draw, plan: Plan) {
  for (const piece of plan.line) dashed(cv, piece.map(at), p.blue, 2, 8)
  for (let i = 1; i < plan.path.length; i++) line(cv, at(plan.path[i - 1]!), at(plan.path[i]!), tone, 2, 3)
  if (plan.out != null) drop(plan.out, p.error)
  if (plan.back) {
    const [dotAt, backAt] = [at(plan.dot), at(plan.back)]
    across(cv, dotAt[1], dotAt[0], backAt[0], p.warning, 0.6, 3)                     // the wait in amber, as the pause line's
    drop(plan.back[0], p.success)
    ring(cv, backAt, 5, 2, p.success)
  }
  if (plan.builds.length) polyline(cv, plan.builds.map(at), p.blue, 3)
  dot(cv, at(plan.dot), 4, p.blue)
}

// The chart's pixels, `columns` by `rows` cells; `lit`: a day's first and last hour in % of the week, its column lit
// under the lines (the pointer is on it: dayhit.tsx)
export function weekPixels(s: WeekSeries, u: Usage, p: Palette, columns: number, rows: number, lit: [number, number] | null = null) {
  const { width, height } = sizeOf(columns, rows)
  const cv = canvas(width, height)
  const at = scale(width, height, [0, 100], [0, 100])
  const tone = p[weekTone(u)]
  if (lit) block(cv, at([lit[0], 100]), at([lit[1], 0]), mix(p.track, p.tick, 0.2), 0.35)
  for (const x of midnights(s) ?? [1, 2, 3, 4, 5, 6].map((d) => (d / 7) * 100)) line(cv, at([x, 0]), at([x, 100]), p.track)   // each day's start
  const used = s.points.map(at)
  area(cv, used, at([0, 0])[1], tone, 0.25)
  const grey = mix(p.track, p.tick, 0.45)
  line(cv, at([s.from, 0]), at([100, 100]), grey, 2)                                                 // the calendar
  const steps = keepSteps(s, u) ?? []
  steps.forEach((step, i) => {                                                                       // where builds stop
    const [from, to] = [at([step.from, step.y]), at([step.to, step.y])]
    across(cv, from[1], from[0], to[0], p.error, 0.6, 3)
    if (steps[i + 1]) upright(cv, to[0], at([step.to, steps[i + 1]!.y])[1], from[1], p.error, 0.6, 3)   // up to the next step
  })
  const drop = (x: number, c: Rgb) => upright(cv, at([x, 0])[0], at([x, 100])[1], at([x, 0])[1], c, 0.6, 3)   // as the Day view's
  const now = used[used.length - 1]
  const plan = budgetPlan(s, u)
  if (plan) budgetMarks({ cv, at, p, tone, drop }, plan)
  else gateMarks({ cv, at, p, tone, drop }, s, u, now)
  polyline(cv, used, tone, 3)
  if (now) dot(cv, now, 5, tone)
  return { rgba: base64(cv.px), width, height }
}

const kept = keeper()

// The chart as an Image's source, drawn again only when a number in it changed (chart.ts)
export const weekPicture = (s: WeekSeries, u: Usage, p: Palette, columns: number, rows: number, still = false, lit: [number, number] | null = null): ImageSource =>
  kept([s, weekTone(u), pauseLine(s, u), resumeLine(s, u), !!u.gate_held, u.gate_mode, u.gate_budget, u.gate_rate, u.gate_rate_from, u.gate_auto_rate, u.gate_auto_day, u.gate_on !== false, u.gate_next ?? null, curveKey(u), u.gate_pieces ?? null, p,
    keepLine(u), keepSteps(s, u), columns, rows, lit],
    () => weekPixels(s, u, p, columns, rows, lit), still)
