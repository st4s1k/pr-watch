// Claude usage on this Mac, from the session logs (~/.claude/projects/**/*.jsonl): every reply records its tokens.
//
//     run-queue.sh usage        last 5 h, today, last 7 days, per day, and the biggest users this week
//     run-queue.sh usage --gate [POINTS] [--cost C] [--running R]
//                               exit 2 (a build waits) by gate.json's "mode" (budget.ts modeOf; R is what the builds
//                               running in the other runners still spend, C this build's expected cost, both in % of
//                               the week). whole: never. workdays and share: while the week plus R and C is over 100 %
//                               less the share kept for the maintainer's own work ("keep_day" a work day left, or
//                               "keep"), whatever else is set. calendar: while the week is over the pace line plus its
//                               points (0 by default; R and C counted only with the resume line off, "resume": false;
//                               the maintainer, 2026-10-14: "disable that fit check when resume is on"); once the week
//                               went over that line, until it is under the resume line, gate.json's gap (5 by default)
//                               lower, worked out again from the week's course at each ask (waited() below;
//                               state/gate-held.json only tells the dev board); never in the last 12 h before the
//                               weekly reset; POINTS only without gate.json. budget and rate (budget.ts: the builds'
//                               own line, an even budget or a rate a day from their use at the day's start) the builds
//                               alone: while their own use plus R and C is over their line, or the week plus them
//                               would pass 100 %. auto (workday.ts: the maintainer's learned work day) as rate, its
//                               rate what is left after the work day × the work days left, evenly to the reset, and the
//                               week plus them held under 100 % less that; no override, no last-12-h exemption
//     run-queue.sh usage --since ISO      all use on this Mac since a moment, every session (not one build's cost)
//     run-queue.sh usage --session SID..  units of those sessions alone: <sid>.jsonl and <sid>/**/*.jsonl (queue.log's cost)
//     run-queue.sh usage --series         the week every 15 minutes, for the dev board's chart in Ghostty (JSON, series()
//                               below), the builds' own use beside it (builds.ts: the runners' sessions)
//     run-queue.sh usage --calibrate W F WEEK_RESET WINDOW_RESET   what /usage says now: W % of the week, F % of the 5 h
//                               window, and when each resets (ISO); later runs estimate both, and the daily pace
//
// The percentages come live from Anthropic when they can be read (live() below, the numbers /usage shows);
// otherwise they are estimated from units and one calibration. The live week's % is whole: the gate and --series add its
// tenths from the replies since it last went up (tenths.ts); the plain run shows it whole, its pace with them, and says
// them after it. Units weigh each token by what it costs (list prices, relative): output 5, input 1, cache write 1.25
// (5 min) or 2 (1 h), cache read 0.1; Sonnet 0.6 of Opus, Haiku 0.2 (the board's reader/cost.ts units(), one rule). Plan
// limits follow cost, so units track them; the percentages are only estimates from one calibration. Replies are counted
// once (message id + request id). A cache of per-file totals (by size and mtime) keeps reruns fast.
//
// The port of usage.py (2026-10-23): the same words, numbers, files and exit codes; py.ts keeps Python's rounding and
// times. Its parts: logs.ts (the session logs), reading.ts (the week's figure), watch.ts (the gate's look), words.ts (what
// it says). Pure: usageworld.mjs reads and writes for it; runner/ts/tools/usage.mjs is the command.
import * as budgets from './budget.ts'
import type { Walk } from './budget.ts'
import { parts, type Row, share } from './builds.ts'
import { DAY, fixed, HOUR, isOSError, isoformat, isValueError, key, KeyError, localMidnight, pyFloat, pyMax, round, seconds,
  strftime } from './py.ts'
import { jsonOf, loadAll, moment, need, parseOr, sessionRows, sum, type UsageWorld, WEEK, who } from './logs.ts'
import { fromAnchor, lineStart, live, liveWeek, saidTenths, weekNow, weekRead, windows } from './reading.ts'
import { AUTOS, course, FREE_HOURS, gate, gateArgs, gatePoints, hold, runnerIds, watch } from './watch.ts'
import { looked, needsWords, side, waitBudget, waitKept, when } from './words.ts'

export { live, when }
export { replies, type UsageWorld } from './logs.ts'

// The week every 15 minutes, for the dev board's chart in Ghostty (specs/board-ghostty.md; the maintainer, 2026-10-14:
// "for the day view it's more rough ... maybe we should take 15 to 30 min"): {points: [[x, y], ...] with x in % of the
// week's time from its start (Monday to Monday) and y in % of the week used: the week's course (course(), the one the
// gate walks); builds: the same for the runners' own sessions (builds.ts; the maintainer, 2026-10-14: "will builds still happen
// the whole week alongside with my own use?"), at the same x; prwatch: what PR Watch's sessions used, the same course
// (its last point is the week's total of theirs; your own sessions are the week less builds less PR Watch at each point);
// from: where the pace line starts (a refill, else 0); opens: where the week's last 12 h start; days: each day's name
// from the start; start: when the week started (ISO), for the Day view's hours}. null with no numbers
export async function series(w: UsageWorld, now: number) {
  const rows = loadAll(w, now - WEEK)              // as the plain run each minute, so the cache keeps the same files
  const week = await weekNow(w, now, rows)
  if (!week) return null
  const [used, weekReset] = week
  const [start, begin] = [weekReset - WEEK, lineStart(w, weekReset, now)]
  const span = seconds(weekReset - start)
  const x = (at: number) => round((seconds(at - start) / span) * 100, 2)
  const drawn = (walk: Walk) => walk.map(([at, y]) => [x(at), round(y, 2)])
  const [mine, theirs] = parts(rows, w.root, runnerIds(w, begin))
  const own = share(mine, rows, used, begin, now)  // course() scales by its rows: the builds' share keeps the week's
  const other = share(theirs, rows, used, begin, now)
  return { points: drawn(course(rows, used, begin, now)), builds: drawn(course(mine, own, begin, now)),
    prwatch: drawn(course(theirs, other, begin, now)), from: x(begin), opens: x(weekReset - FREE_HOURS * HOUR),
    days: [0, 1, 2, 3, 4, 5, 6].map((d) => strftime(start + d * DAY, '%a')), start: isoformat(start) }
}

// The builds' own use so far, in words: "builds 36.1 % of the week since Mon 07:59 (the runners' own sessions) · PR Watch
// 7.9 %"
export function buildsSaid(w: UsageWorld, rows: Row[], used: number, weekReset: number, now: number): string {
  const begin = lineStart(w, weekReset, now)
  const [mine, theirs] = parts(rows, w.root, runnerIds(w, begin))
  return `builds ${fixed(share(mine, rows, used, begin, now), 1)} % of the week since ${strftime(begin, '%a %H:%M')} ` +
    `(the runners' own sessions) · PR Watch ${fixed(share(theirs, rows, used, begin, now), 1)} %`
}

// --gate: before a build, exit 2 and it waits (the wait's words on stderr)
export async function gateRun(w: UsageWorld, args: string[], now: number): Promise<number> {
  const [gatePts, rule] = gatePoints(w)              // the board's Gate box sets them (the maintainer, 2026-10-07:
  const [given, cost0, running0] = gateArgs(args)   // "a pacing mechanism, so that we could stretch the use of
  const points = !Object.keys(rule).length && given !== null ? given : gatePts   // claude for the whole week")
  let [cost, running] = [cost0, running0]
  const mode = budgets.modeOf(rule)
  const waits = (words: string | null) => {
    if (words === null) return 0
    w.err(words)
    return 2
  }
  if (mode === 'whole') {                            // builds never wait (the maintainer, 2026-10-06: "how about adding a
    hold(w, null, null)                              // toggle for the gate?"; since 2026-10-15 a choice of "Builds may use")
    return 0
  }
  if (mode === 'workdays' || mode === 'share') {     // the maintainer's own share (2026-10-15: "I want at least 20% left
    const [, week] = await weekRead(w, now)          // for my work"), no override and no last-12-h exemption
    hold(w, null, null)
    return week ? waits(waitKept(week, budgets.kept(rule, now, week[1]), cost, running)) : 0
  }
  if (AUTOS.includes(mode)) {                        // its own line and share (2026-10-15: "yes"): no override and no
    const [rows, week] = await weekRead(w, now)      // last-12-h exemption
    return week ? waits(waitBudget(w, rows, week[0], week[1], now, mode, rule, cost, running, null)) : 0
  }
  const override = w.files.override
  if (w.exists(override) && (w.read(override) ?? '').trim() === strftime(now, '%Y-%m-%d')) return 0
  const [rows, week] = await weekRead(w, now)        // read once: the week's figure and its course
  if (!week) return 0                                // no calibration: no gate (say so elsewhere)
  const [used, weekReset] = week
  if (mode === 'budget' || mode === 'rate') {        // the builds' own line (budget.ts)
    return waits(waitBudget(w, rows, used, weekReset, now, mode, rule, cost, running, override))
  }
  const [, drop] = watch(w, rows, used, weekReset, now, points, rule)   // the resume line while builds wait
  if (rule.resume !== false) [cost, running] = [0.0, 0.0]   // the resume line on: the two lines alone, no cost counted
  const gt = gate(w, used, weekReset, now, points, cost + running, drop, rule)
  if (!gt.waits) return 0
  const slack = (points !== 0 ? `, ${fixed(points, 0)} % allowed` : '') + (drop !== 0 ? `, ${fixed(points - drop, 0)} % to go on after a pause` : '')
  const back = gt.back !== null ? `Room about ${when(gt.back, now)}, n` : 'N'
  return waits(`Build waits for room: ${fixed(used, 1)} % of the week is used, the calendar is at ${fixed(gt.calendar, 1)} % ` +
    `(${side(used, gt.calendar)}${slack}).${needsWords(cost, running)} ${back}o pause from ${strftime(gt.opens, '%a %H:%M')}. ` +
    `Small fixes can go on; the maintainer lifts it for today with: date +%Y-%m-%d > ${override}\n`)
}

// --calibrate WEEK% WINDOW% WEEK_RESET WINDOW_RESET (ISO)
export function calibrate(w: UsageWorld, args: string[], now: number) {
  const [weekPct, windowPct] = [pyFloat(args[1]), pyFloat(args[2])]
  const [weekReset, windowReset] = [moment(args[3])!, moment(args[4])!]
  const rows = loadAll(w, now - 8 * DAY)
  const weekUnits = sum(rows, (r) => r.at >= lineStart(w, weekReset.us, now))   // after a refill: since it
  const windowUnits = sum(rows, (r) => r.at >= windowReset.us - 5 * HOUR)
  if (weekPct === 0 || windowPct === 0) throw new Error('float division by zero')
  w.write(w.files.calibration, JSON.stringify({ at: isoformat(now), week_reset: isoformat(weekReset.us, weekReset.zone ?? 'naive'),
    window_reset: isoformat(windowReset.us, windowReset.zone ?? 'naive'), week_per_pct: weekUnits / weekPct,
    window_per_pct: windowUnits / windowPct }))
  w.out(`calibrated: 1 % of the week = ${fixed(weekUnits / weekPct / 1e6, 2)} M units, ` +
    `1 % of a 5 h window = ${fixed(windowUnits / windowPct / 1e6, 2)} M units`)
}

// The plain run: last 5 h, today, last 7 days, the live (or estimated) week and its pace, per day, the biggest users
export async function report(w: UsageWorld, now: number) {
  const rows = loadAll(w, now - WEEK)
  const total = (since: number) => sum(rows, (r) => r.at >= since)
  const today = localMidnight(now)
  const [window, week] = [total(now - 5 * HOUR), total(now - WEEK)]
  let est: string | null = null
  let seen: [number, number] | null = null           // the week's % and its reset, once read
  const [points, rule] = gatePoints(w)
  const real = await live(w, now)
  if (real) {
    const used = liveWeek(w, real, now, rows)       // the gate's figure: its pace and times, the shown % whole
    seen = [used, real.weekReset.us]
    const said = looked(w, rows, used, real.weekReset.us, now, points, rule)
    const daysLeft = pyMax(seconds(real.weekReset.us - now) / 86400, 0.01)
    const inWin = real.windowReset ? `${fixed(real.window, 0)} % of this 5 h window (resets ${strftime(real.windowReset.us, '%H:%M')})`
      : '0 % of this 5 h window (none open)'
    est = `  ${inWin} · ${fixed(real.week, 0)} % of the week (resets ${strftime(real.weekReset.us, '%a %d %H:%M')}), ` +
      `${fixed((100 - real.week) / daysLeft, 0)} % a day left to spend; ${said}${saidTenths(used, real.week)} (live, from Anthropic)`
    try {                                            // keep the estimate honest for when live() fails
      const weekUnits = total(lineStart(w, real.weekReset.us, now))   // after a refill, the % counts from it
      const windowUnits = total(need(real.windowReset?.us ?? null) - 5 * HOUR)
      if (real.week >= 1 && real.window >= 1) {
        w.write(w.files.calibration, JSON.stringify({ at: isoformat(now), week_reset: isoformat(real.weekReset.us, real.weekReset.zone ?? 'naive'),
          window_reset: isoformat(real.windowReset!.us, real.windowReset!.zone ?? 'naive'), week_per_pct: weekUnits / real.week,
          window_per_pct: windowUnits / real.window }))
      }
    } catch (e) {                                    // TypeError: no 5 h window open, nothing to calibrate
      if (!isOSError(e) && !(e instanceof TypeError)) throw e
    }
  }
  try {
    if (real) throw new KeyError('live')
    const cal = jsonOf(w.read(w.files.calibration))
    const kept = fromAnchor(w, rows, cal, now)
    if (kept) {
      seen = [kept.week, kept.weekReset]
      const said = looked(w, rows, kept.week, kept.weekReset, now, points, rule)
      const daysLeft = pyMax(seconds(kept.weekReset - now) / 86400, 0.01)
      const inWin = kept.window !== null ? `≈ ${fixed(kept.window, 0)} % of this 5 h window (resets ${strftime(kept.windowReset!.us, '%H:%M')})`
        : 'the 5 h window of the last reading has ended'
      est = `  ${inWin} · ≈ ${fixed(kept.week, 0)} % of the week (resets ${strftime(kept.weekReset, '%a %d %H:%M')}), ` +
        `${fixed((100 - kept.week) / daysLeft, 0)} % a day left to spend; ${said} (from the reading of ${strftime(kept.since, '%a %H:%M')} on)`
      throw new KeyError('anchored')
    }
    const [weekReset, start, end] = windows(rows, cal, now)
    const weekPct = total(lineStart(w, weekReset, now)) / (key(cal, 'week_per_pct') as number)
    seen = [weekPct, weekReset]
    const daysLeft = pyMax(seconds(weekReset - now) / 86400, 0.01)
    const said = looked(w, rows, weekPct, weekReset, now, points, rule)
    const inWindow = start !== null ? `≈ ${fixed(total(start) / (key(cal, 'window_per_pct') as number), 0)} % of this 5 h window (resets ${strftime(end!, '%H:%M')})`
      : 'no 5 h window open'
    est = `  ${inWindow} · ≈ ${fixed(weekPct, 0)} % of the week (resets ${strftime(weekReset, '%a %d %H:%M')}), ` +
      `${fixed((100 - weekPct) / daysLeft, 0)} % a day left to spend; ${said}`
  } catch (e) {
    if (!isOSError(e) && !isValueError(e) && !(e instanceof KeyError)) throw e
    est ??= '  (no calibration: run-queue.sh usage --calibrate <week %> <5h %> <week reset ISO> <5h reset ISO>, from /usage)'
  }
  w.out(`last 5 h ${fixed(window / 1e6, 1)} M · today ${fixed(total(today) / 1e6, 1)} M · 7 days ${fixed(week / 1e6, 1)} M units`)
  w.out(est)
  const days = new Map<string, number>()
  for (const r of rows) {
    const d = strftime(r.at, '%a %d')
    days.set(d, (days.get(d) ?? 0) + r.units)
  }
  const byDate = [...days].sort((a, b) => (a[0].slice(-2) < b[0].slice(-2) ? -1 : a[0].slice(-2) > b[0].slice(-2) ? 1 : 0))
  w.out('per day: ' + byDate.map(([d, u]) => `${d} ${fixed(u / 1e6, 1)} M`).join(' · '))
  const users = new Map<string, number>()
  for (const r of rows) {
    const name = who(r.path, w.root, w.home)
    users.set(name, (users.get(name) ?? 0) + r.units)
  }
  w.out('biggest this week:')
  for (const [name, u] of [...users].sort((a, b) => (-a[1] < -b[1] ? -1 : -a[1] > -b[1] ? 1 : 0)).slice(0, 8)) {
    w.out(`  ${fixed(u / 1e6, 1).padStart(6)} M  ${name}`)
  }
  if (seen) w.out(buildsSaid(w, rows, seen[0], seen[1], now))
}

// run-queue.sh usage <args>: what it prints, and its exit status (2: a build waits)
export async function main(args: string[], w: UsageWorld): Promise<number> {
  const now = w.now()
  const [first] = args
  if (first === '--series') {
    w.out(JSON.stringify((await series(w, now)) ?? {}))
    return 0
  }
  if (first === '--calibrate') {
    calibrate(w, args, now)
    return 0
  }
  if (first === '--gate') return gateRun(w, args.slice(1), now)
  if (first === '--session') {
    const rows = sessionRows(w, args.slice(1))
    w.out(`${fixed(sum(rows, () => true) / 1e6, 2)} M units (${rows.length} replies)`)
    return 0
  }
  if (first === '--since') {
    const since = args[1]
    if (since === undefined) throw new Error('list index out of range')
    const rows = loadAll(w, need(parseOr(since)))
    w.out(`${fixed(sum(rows, () => true) / 1e6, 2)} M units since ${since} (${rows.length} replies)`)
    return 0
  }
  await report(w, now)
  return 0
}
