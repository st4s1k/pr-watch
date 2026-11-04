// Claude usage on this Mac, from the session logs (~/.claude/projects/**/*.jsonl): every reply records its tokens.
//
//     run-queue.sh usage        in Rust: prw-dev run usage (last 5 h, today, 7 days, the week in words, per day, the biggest)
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
//     run-queue.sh usage --series         in Rust: prw-dev run usage --series (board-window/src/cmds/usage/)
//     run-queue.sh usage --calibrate W F WEEK_RESET WINDOW_RESET   what /usage says now: W % of the week, F % of the 5 h
//                               window, and when each resets (ISO); later runs estimate both, and the daily pace
//
// The percentages come live from Anthropic when they can be read (live() below, the numbers /usage shows);
// otherwise they are estimated from units and one calibration. The live week's % is whole: the gate and --series add its
// tenths from the replies since it last went up (tenths.ts); the plain run (in Rust) shows it whole, its pace with them.
// Units weigh each token by what it costs (list prices, relative): output 5, input 1, cache write 1.25 (5 min) or 2 (1 h),
// cache read 0.1; Sonnet 0.6 of Opus, Haiku 0.2 (the board's reader/cost.ts units(), one rule). Plan limits follow cost,
// so units track them; the percentages are only estimates from one calibration. Replies are counted once (message id +
// request id). A cache of per-file totals (by size and mtime) keeps reruns fast.
//
// The port of usage.py (2026-10-23): the same words, numbers, files and exit codes; py.ts keeps Python's rounding and
// times. Its parts: logs.ts (the session logs), reading.ts (the week's figure), watch.ts (the gate's look), words.ts (what
// it says). Pure: usageworld.mjs reads and writes for it; runner/ts/tools/usage.mjs is the command.
import * as budgets from './budget.ts'
import { DAY, fixed, HOUR, isoformat, pyFloat, strftime } from './py.ts'
import { loadAll, moment, need, parseOr, sessionRows, sum, type UsageWorld } from './logs.ts'
import { lineStart, live, weekRead } from './reading.ts'
import { AUTOS, gate, gateArgs, gatePoints, hold, watch, workDay } from './watch.ts'
import { needsWords, side, waitBudget, waitKept, when } from './words.ts'

export { live, when }
export { replies, type UsageWorld } from './logs.ts'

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
    return week ? waits(waitKept(week, budgets.kept(rule, now, week[1], null, mode === 'workdays' ? workDay(w, now).end : undefined), cost, running)) : 0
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

// run-queue.sh usage <args>: what it prints, and its exit status (2: a build waits)
export async function main(args: string[], w: UsageWorld): Promise<number> {
  const now = w.now()
  const [first] = args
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
  w.err('usage: the plain run is in Rust: prw-dev run usage\n')
  return 2
}
