// The usage gate's look at the week (usage.ts): gate.json's rule, the week's course every 15 minutes, whether builds
// wait now (worked out again from the course at every look; state/gate-held.json tells the board), the pause line's
// gate(), and in budget, rate, auto and auto-daily mode the builds' own line (budget.ts, pieces.ts, workday.ts). Pure.
import * as budgets from './budget.ts'
import type { Line, Rule, Walk } from './budget.ts'
import { parts, type Row, runnerIds as idsOf, share } from './builds.ts'
import * as curve from './curve.ts'
import type { Curve } from './curve.ts'
import * as pieces from './pieces.ts'
import { DAY, HOUR, isDict, isoformat, key, MINUTE, pyFloat, pyMax, truthy } from './py.ts'
import { average, DAYS, endHour, learned, type Workday } from './workday.ts'
import { jsonOf, loadAll, type UsageWorld, WEEK } from './logs.ts'
import { lineStart } from './reading.ts'

export const FREE_HOURS = 12                         // no pause in the week's last 12 h: what is left is used
export const GAP = 5.0                               // the resume line under the pause line, by default
export const SERIES_STEP = 15 * MINUTE               // the course: a point every 15 minutes, a spike within an hour shows
export const AUTOS = ['auto', 'auto-daily']          // the modes that keep to the reset: no override, no free 12 h

// gate.json's points, the slack above the pace line (0 when there is none); and the gate itself ({} when none)
export function gatePoints(w: UsageWorld): [number, Rule] {
  let rule: unknown
  try {
    rule = jsonOf(w.read(w.files.gate))
  } catch {
    rule = {}
  }
  const r = isDict(rule) ? rule : {}
  try {
    return [pyFloat(r.points ?? 0), r]
  } catch {
    return [0.0, r]
  }
}

// Where builds go on after a wait, in points above the pace line: gate.json's gap under the pause points (5 by default;
// the maintainer, 2026-10-14: "the unpause line which will be below the pause line and configurable", then "5"), never
// under the line itself; with its switch off (gate.json "resume": false; "I'd rather make it a toggle instead of setting
// it to 0") the pause line itself, the gap kept
export function resumePoints(points: number, rule: Rule): number {
  if (rule.resume === false) return points
  let gap: number
  try {
    gap = pyMax(0.0, pyFloat(rule.gap ?? GAP))
  } catch {
    gap = GAP
  }
  return pyMax(0.0, points - gap)
}

// The week's course: [moment, % of the week used], SERIES_STEP apart from `begin` (where the pace line starts), the last
// one `now` at `used` (the week as the gate reads it, live: the whole % with its tenths): the replies' units since
// `begin` added up, scaled so they end at it. series() draws it; waited() walks the gate along it
export function course(rows: Row[], used: number, begin: number, now: number): Walk {
  const rs = rows.filter((r) => begin <= r.at && r.at <= now).map((r) => [r.at, r.units] as [number, number])
    .sort((a, b) => a[0] - b[0] || a[1] - b[1])
  const total = rs.reduce((n, r) => n + r[1], 0)
  const scale = total ? used / total : 0            // the replies' units in % of the week as the gate reads it
  const points: Walk = []
  let [spent, i, at] = [0.0, 0, begin]
  while (at < now) {
    while (i < rs.length && rs[i]![0] <= at) [spent, i] = [spent + rs[i]![1], i + 1]
    points.push([at, spent * scale])
    at += SERIES_STEP
  }
  return [...points, [now, used]]
}

// Whether builds wait now, worked out again at every look from the week's own course (course() above), nothing
// remembered between looks (the maintainer, 2026-10-14: "don't rely on crossing over event, it can be already crossed
// over"; a long build crossed the pause line with nobody looking, the next ask found the line caught up and builds went
// on: "I thought it was supposed to unpause in 8 hours"). Walking the course forward, a wait starts where the week is over
// the pause line (the calendar there plus the points, from 0: curve.ts) and ends where it is at or under the resume line
// (resumePoints); none in the week's last 12 h; with the resume line off, over the pause line now is all it takes.
// gate.json as it is now counts for the whole week: a pause moved below the use waits until the resume line reaches it.
// `rows`: the last 7 days' replies, null when they cannot be read (then only now counts). When the wait now began, null
// when builds go on
export function waited(w: UsageWorld, rows: Row[] | null, used: number, weekReset: number, now: number, points: number, rule: Rule) {
  const start = lineStart(w, weekReset, now)
  const [span, opens] = [weekReset - start, weekReset - FREE_HOURS * HOUR]
  const drop = points - resumePoints(points, rule)
  let since: number | null = null
  for (const [at, y] of course(rows ?? [], used, start, now)) {
    const calendar = ((at - start) / span) * 100    // as gate() reads it
    if (at >= opens) since = null
    else if (since === null && y > budgets.pauseAt(calendar, points, 0.0, rule)) since = at
    else if (since !== null && y <= budgets.pauseAt(calendar, points, drop, rule)) since = null
  }
  return since
}

// What the dev board reads (state/gate-held.json, its gate_held): while builds wait, when the wait began and its week;
// removed when they go on. Nothing reads it to decide: waited() works it out at every look
export function hold(w: UsageWorld, weekReset: number | null, since: number | null) {
  if (since !== null && weekReset !== null) w.replace(w.files.held, JSON.stringify({ since: isoformat(since), week_reset: isoformat(weekReset) }))
  else w.remove(w.files.held)
}

// The gate's look at the week, before each build (--gate) and each minute the dev board reads it (the plain run):
// whether builds wait (waited() above), told to the board (hold()); the line a build must fit under now, in points above
// the pace line: the resume line while builds wait, else the pause line; and how far the line is dropped for it (the
// points less that)
export function watch(w: UsageWorld, rows: Row[] | null, used: number, weekReset: number, now: number, points: number, rule: Rule): [number, number] {
  const since = waited(w, rows, used, weekReset, now, points, rule)
  hold(w, weekReset, since)
  return since !== null ? [points, points - resumePoints(points, rule)] : [points, 0.0]
}

export const runnerIds = (w: UsageWorld, since: number) => idsOf(w.answers(w.files.sessions) ?? [], since)

// The builds' own use since the pace line starts, in % of the week (builds.ts), and their course (course())
export function buildsNow(w: UsageWorld, rows: Row[] | null, used: number, weekReset: number, now: number): [number, Walk] {
  const begin = lineStart(w, weekReset, now)
  const [mine] = parts(rows ?? [], w.root, runnerIds(w, begin))
  const own = share(mine, rows ?? [], used, begin, now)
  return [own, course(mine, own, begin, now)]
}

// The calibration's units in 1 % of the week; null when there is none
export function weekPerPct(w: UsageWorld): unknown {
  try {
    return key(jsonOf(w.read(w.files.calibration)), 'week_per_pct')
  } catch {
    return null
  }
}

// The maintainer's average work day in % of the week and usual end of day in hours (workday.ts), worked out once a day
// from the last 28 days' logs; budget.ts's "keep_day" and 18:00 before they can be (no calibration, no logs). Read in
// auto-daily and in the work days left
export function workDay(w: UsageWorld, now: number): Workday {
  const compute = () => {
    const ids = runnerIds(w, now - DAYS * DAY)
    const rows = loadAll(w, now - (DAYS + 1) * DAY)
    const perPct = weekPerPct(w)
    return { day: truthy(perPct) ? average(rows, w.root, ids, perPct as number, now) : null, end: endHour(rows, w.root, ids, now) }
  }
  const work = learned(now, w.read(w.files.workday), compute, (text) => w.replace(w.files.workday, text))
  return { day: work.day ?? budgets.DEFAULTS.keep_day!, end: work.end }
}

// Where the builds' wait stops: the week's last 12 h, but never in auto or auto-daily (they keep to the reset)
export const buildsOpens = (mode: string, weekReset: number) => (AUTOS.includes(mode) ? weekReset : weekReset - FREE_HOURS * HOUR)

// Where the week may go for the builds, %: 100, auto-daily less the share kept for the maintainer
export const topOf = (mode: string, rule: Rule, now: number, reset: number, work: Workday | null) =>
  mode === 'auto-daily' ? 100 - budgets.kept(rule, now, reset, work?.day, work?.end) : 100

// The gate's look in budget, rate, auto and auto-daily mode (budget.ts): whether the builds wait, from their own course
// (budget.ts waited), told to the board (hold()); the builds' own use now, their line now (a Line, or the curve) and, in
// auto-daily, the work day and end it keeps (null in the others). Auto-daily's pieces are kept (pieces.ts)
export function watchBuilds(w: UsageWorld, rows: Row[] | null, used: number, weekReset: number, now: number, mode: string,
  rule: Rule): [number, Line | Curve, Workday | null] {
  const [own, walk] = buildsNow(w, rows, used, weekReset, now)
  const start = lineStart(w, weekReset, now)
  const daily = mode === 'auto-daily'
  const weekWalk = daily ? course(rows ?? [], used, start, now) : null
  const work = daily ? workDay(w, now) : null
  let lineFor: (at: number) => Line | Curve
  if (daily) {
    const saved = pieces.load(w.read(w.files.pieces), weekReset, start)
    let made = saved
    if (rows !== null || !saved.length) {            // a read that failed (two runs at once): no new piece from nothing
      made = pieces.update(saved, walk, weekWalk!, now, weekReset, work!.day, work!.end)
      if (rows !== null && !pieces.same(made, saved)) w.replace(w.files.pieces, pieces.text(weekReset, start, made))
    }
    lineFor = pieces.lineFor(made, weekReset)
  } else {
    lineFor = budgets.lineMaker(mode, rule, walk, start, weekReset, weekWalk, work?.day, work?.end)
  }
  hold(w, weekReset, budgets.waited(walk, lineFor, buildsOpens(mode, weekReset)))
  return [own, lineFor(now), work]
}

// What the gate does now. The pace line runs from the week's start (or a refill) to its reset, 0 to 100 %; a build
// waits while the week used plus `need` (what the builds running still spend and its own cost, in %) is over the pause
// line (curve.ts: from 0, turning into the calendar plus `points`, less `drop` while waiting for the resume line), never
// in the last 12 h before the reset: room for the next build (the maintainer, 2026-10-13: "yes"), as the dev board's
// devboard/hooks/gateroom.ts says it. {calendar: the line now in %, start: a refill's moment or null, waits, free: the
// last 12 h, back: when the pause line reaches used + need if nothing more is used, null when not before opens, opens:
// where the last 12 h start}
export function gate(w: UsageWorld, used: number, weekReset: number, now: number, points: number, needed = 0.0, drop = 0.0,
  rule: Rule | null = null) {
  const r = rule && Object.keys(rule).length ? rule : {}
  const start = lineStart(w, weekReset, now)
  const span = weekReset - start
  const calendar = ((now - start) / span) * 100
  const opens = weekReset - FREE_HOURS * HOUR
  const free = now >= opens
  const over = used + needed > budgets.pauseAt(calendar, points, drop, r)
  const back = over ? curve.first((at) => budgets.pauseAt(curve.calendar(start, weekReset, at), points, drop, r) >= used + needed, now, opens) : null
  return { calendar, start: span < WEEK ? start : null, waits: over && !free, free, back, opens }
}

// --gate's own words: POINTS (null when not given), --cost C and --running R in % of the week (0 when not given or not a
// number: the gate then looks at the week alone, never at a figure it cannot read)
export function gateArgs(argv: string[]): [number | null, number, number] {
  const figures: Record<string, number> = { '--cost': 0.0, '--running': 0.0 }
  const rest: string[] = []
  for (let i = 0; i < argv.length;) {
    const a = argv[i]!
    if ((a === '--cost' || a === '--running') && i + 1 < argv.length) {
      try {
        figures[a] = pyMax(0.0, pyFloat(argv[i + 1]))
      } catch {}
      i += 2
    } else {
      rest.push(a)
      i += 1
    }
  }
  let points: number | null
  try {
    points = rest.length ? pyFloat(rest[0]) : null
  } catch {
    points = null
  }
  return [points, figures['--cost']!, figures['--running']!]
}
