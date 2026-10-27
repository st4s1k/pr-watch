// The Usage card's Day view as a picture (its numbers: dayview.ts): a faint line at every hour and a stronger one every
// 3 h, what was used so far with the area under it and a dot at now in the week's tone, the calendar as a grey line,
// where builds pause as an amber dashed line, where they go on after a wait as a green one, and the zig-zag dotted
// from now (zigzag.ts; not where it rides the pause line, as the week's), a ring where it first meets the pause line (a
// dotted drop under it), to the day's end; while builds wait now, its flat part thin, dashed and green to where they go
// on, as the week's. The gate's room at now (dayroom.ts) as a bar on the
// dot at true size: what the builds running still spend in the week's tone, the next build's cost on top, green when
// it fits under the pause line, red when it waits, then a dotted line from its top to an amber ring where builds go on
// and a dotted drop under it; where builds stop for the share you keep as a thin red dashed line across, as the
// week's, when it is within the day's height. In budget mode the builds' line blue and dashed, their own use a blue
// line with its dot, as the week's. With who used what (daybands.ts) the area under all use is three bands in the week
// chart's colours, bottom to top builds, PR Watch, your sessions, each top a thin line in the card's surface colour, and
// the line the week allows that day and the calendar sit on a ring of that colour (the maintainer, 2026-10-21: "all
// looks good"); under the chart a strip of the day's hours stacked the same way. No words in it: the hours are a text
// row under it. Pure, no $.
import type { ImageSource } from 'claude-code'
import { clipPath, keeper, scale, sizeOf, type At } from './chart.ts'
import { HOUR, type Day } from './dayview.ts'
import { base64 } from './base64.ts'
import { mix, type Palette, type Rgb } from './palette.ts'
import { across, area, block, canvas, dashed, dot, line, polyline, ring, upright, type Canvas, type Point } from './pixels.ts'
import { rides } from './zigzag.ts'

const BAR = 8                                          // the room's bar: this many pixels each side of now, wider than the dot
const RING = 6                                         // a ring's radius, in pixels

// The chart's pixels, `columns` by `rows` cells, the used and the pace in `tone`
export function dayPixels(day: Day, tone: Rgb, p: Palette, columns: number, rows: number) {
  const { width, height } = sizeOf(columns, rows)
  const cv = canvas(width, height)
  const at = scale(width, height, [day.from, day.to], [day.low, day.high])
  const [top, foot] = [at([day.from, day.high])[1], at([day.from, day.low])[1]]
  const draw = (l: At[], c: Rgb, dash: number, thick = 2) => {    // a line cut to the chart's height, a path in runs
    for (const run of clipPath(l, [day.low, day.high])) dashed(cv, run.map(at), c, thick, dash)
  }
  const ringed = (l: At[], c: Rgb, dash: number) => {              // on a ring of the card's colour, so it reads over the bands
    draw(l, p.surface, 0, 4)
    draw(l, c, dash)
  }
  for (let h = 1; h < 24; h++) upright(cv, at([day.from + h * HOUR, 0])[0], top, foot, p.track, h % 3 ? 0.45 : 1)   // the hours
  const used = day.used.map((a) => at(a))
  if (day.who) bands(cv, day.who.bands, at, foot, p)
  else area(cv, used, foot, tone, 0.25)
  ringed(day.calendar, mix(p.track, p.tick, 0.45), 0)
  ringed(day.allowed, p.tick, 8)
  const steps = day.keep ?? []
  const inside = (y: number) => Math.max(day.low, Math.min(day.high, y))
  steps.forEach((step, i) => {                                                          // where builds stop: a step at each work day's end
    const [from, to] = [at([step.from, step.y]), at([step.to, step.y])]
    if (step.y >= day.low && step.y <= day.high) across(cv, from[1], from[0], to[0], p.error, 0.6, 3)
    const next = steps[i + 1]
    if (next && inside(next.y) !== inside(step.y)) upright(cv, to[0], at([step.to, inside(next.y)])[1], at([step.to, inside(step.y)])[1], p.error, 0.6, 3)
  })
  if (day.line) draw(day.line, p.warning, 8)
  if (day.resume) draw(day.resume, p.success, 8)
  if (day.builds) {                                                                     // budget mode, as the week's
    for (const piece of day.builds.line) draw(piece, p.blue, 8)
    if (day.builds.used.length) polyline(cv, day.builds.used.map((a) => at(a)), p.blue, 3)
    dot(cv, at(day.builds.dot), 4, p.blue)
  }
  const now = used[used.length - 1]!
  const [z0, z1] = [day.zig[0], day.zig[1]]
  const waits = day.over && !!z0 && !!z1 && z1[1] === z0[1]                             // builds wait now: its flat part
  for (let i = waits ? 2 : 1; i < day.zig.length; i++) {                                // the zig-zag: none on the pause line, as the week's
    if (!rides(day.line, day.zig[i - 1]!, day.zig[i]!)) draw([day.zig[i - 1]!, day.zig[i]!], tone, 3)
  }
  if (waits) across(cv, at(z0!)[1], at(z0!)[0], at(z1!)[0], p.warning, 0.6, 3)          // thin and amber, as the week's
  if (day.cross) marked(cv, at(day.cross), foot, tone)
  if (day.back) marked(cv, at(day.back), foot, p.success)                                // where builds go on, in green
  polyline(cv, used, tone, 3)
  dot(cv, now, 5, tone)
  if (day.room) drawRoom(cv, barOf(day, at), day.room.fits, foot, tone, p)   // over the dot: a small build still shows
  return { rgba: base64(cv.px), width, height }
}

// The bands, from the top down: all use in your sessions' colour, PR Watch's and the builds' over it, a thin line of the
// card's colour on each top
function bands(cv: Canvas, b: NonNullable<Day['who']>['bands'], at: (a: At) => Point, foot: number, p: Palette) {
  for (const [path, c] of [[b.all, p.sessions], [b.prwatch, p.prwatch], [b.builds, p.builds]] as const) {
    area(cv, path.map(at), foot, c, 0.85)
    polyline(cv, path.map(at), p.surface, 1)
  }
}

// A ring at `met` and a dotted drop under it to the chart's foot
function marked(cv: Canvas, met: Point, foot: number, c: Rgb) {
  upright(cv, met[0], met[1] + RING, foot, c, 0.6, 3)
  ring(cv, met, RING, 2, c)
}

// The gate's room in pixels: the bar's left and right, its foot on the dot, where the builds running end, the next
// build's top; the ring where builds go on for it, null when it fits or that is past the day
export function barOf(day: Day, at: (a: At) => Point) {
  const [x, y] = day.used[day.used.length - 1]!
  const [mid, base] = at([x, y])
  const { running, cost } = day.room || { running: 0, cost: 0 }
  return { left: mid - BAR, right: mid + BAR, base, running: at([x, y + running])[1], top: at([x, y + running + cost])[1],
    ring: day.ring ? at(day.ring) : null }
}

// The bar, the next build's top in green or red; when it waits the dotted line from that top to the ring
function drawRoom(cv: Canvas, bar: ReturnType<typeof barOf>, fits: boolean, foot: number, tone: Rgb, p: Palette) {
  block(cv, [bar.left, bar.running], [bar.right, bar.base], tone, 0.7)
  block(cv, [bar.left, bar.top], [bar.right, bar.running], fits ? p.success : p.error)
  if (!bar.ring) return
  if (bar.ring[0] - RING > bar.right) line(cv, [bar.right, bar.top], [bar.ring[0] - RING, bar.ring[1]], p.error, 2, 3)
  marked(cv, bar.ring, foot, p.warning)
}

const kept = keeper()
const keptHours = keeper()

// The chart as an Image's source, drawn again only when a number in it changed (chart.ts)
export const dayPicture = (day: Day, tone: Rgb, p: Palette, columns: number, rows: number, still = false): ImageSource =>
  kept([day, tone, p, columns, rows], () => dayPixels(day, tone, p, columns, rows), still)

// The day's hours as a strip: 24 columns on the chart's hours, each stacked as its bands (builds at the foot, PR Watch,
// your sessions on top), tallest the most-used hour; null without who used what
export function hourPixels(day: Day, p: Palette, columns: number, rows: number) {
  const { width, height } = sizeOf(columns, rows)
  const cv = canvas(width, height)
  const hours = day.who?.hours ?? []
  const at = scale(width, height, [day.from, day.to], [0, 1])
  const most = Math.max(1e-9, ...hours.map((h) => h.builds + h.prwatch + h.sessions))
  const [foot, room] = [height - 2, height - 4]
  hours.forEach((h, n) => {
    const [left, right] = [at([day.from + n * HOUR, 0])[0] + 1, at([day.from + (n + 1) * HOUR, 0])[0] - 1]
    let top = foot
    for (const [part, c] of [[h.builds, p.builds], [h.prwatch, p.prwatch], [h.sessions, p.sessions]] as const) {
      const next = top - (part / most) * room
      if (part > 0) block(cv, [left, next], [right, top], c, 0.85)
      top = next
    }
  })
  return { rgba: base64(cv.px), width, height }
}

export const hourPicture = (day: Day, p: Palette, columns: number, rows = 2, still = false): ImageSource =>
  keptHours([day.who?.hours, day.from, day.to, p, columns, rows], () => hourPixels(day, p, columns, rows), still)
