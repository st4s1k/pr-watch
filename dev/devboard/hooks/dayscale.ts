// The Day view's scale (the maintainer, 2026-10-21: "the day chart counts that day's own use from 0 at 07:00, not a
// slice of the week", frames 9-11: "all looks good"): every height of the day takes off the week used at its first hour
// (the builds' lines and use, their own at that hour), so the day starts at 0 and its top is that day's use, or the
// highest of today's zig-zag, its meeting with the pause line, the gate's room and its ring, whichever goes higher; at
// least 1. The same for every day, today included. Pure, no $.
import type { At } from './chart.ts'
import type { Day } from './dayview.ts'

const down = (by: number) => ([x, y]: At): At => [x, y - by]

export function dayScaled(day: Day): Day {
  const lower = down(day.base)
  const used = day.used.map(lower)
  const [cross, ring, zig] = [day.cross && lower(day.cross), day.ring && lower(day.ring), day.zig.map(lower)]
  const roomTop = (used[used.length - 1]?.[1] ?? 0) + (day.room ? day.room.running + day.room.cost : 0)
  const high = Math.max(1, ...used.map(([, y]) => y), ...zig.map(([, y]) => y), cross?.[1] ?? 0, ring?.[1] ?? 0, roomTop)
  const builds = day.builds && { ...day.builds, line: day.builds.line.map((piece) => piece.map(down(day.builds!.base))),
    used: day.builds.used.map(down(day.builds.base)), dot: down(day.builds.base)(day.builds.dot) }
  return { ...day, low: 0, high, used, zig, cross, ring, back: day.back && lower(day.back), builds,
    calendar: [lower(day.calendar[0]), lower(day.calendar[1])], line: day.line && day.line.map(lower), resume: day.resume && day.resume.map(lower),
    keep: day.keep && day.keep.map((step) => ({ ...step, y: step.y - day.base })) }
}
