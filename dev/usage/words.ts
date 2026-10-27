// What the usage gate says (usage.ts): the pace words of the plain run's second line (the dev board and the get-usage
// skill read them) and a wait's words on stderr when a build waits. Pure.
import * as budgets from './budget.ts'
import type { Line, Rule } from './budget.ts'
import type { Row } from './builds.ts'
import * as curve from './curve.ts'
import type { Curve } from './curve.ts'
import { fixed, g, localDay, round, strftime } from './py.ts'
import type { UsageWorld } from './logs.ts'
import type { Workday } from './workday.ts'
import { AUTOS, buildsOpens, gate, hold, topOf, watch, watchBuilds } from './watch.ts'

export type Builds = { mode: string; own: number; line: Line | Curve; rule: Rule; work: Workday | null }

// The gate's look by gate.json's mode and the pace words with it (pace()): the calendar's watch() sets the board's held
// word; budget, rate, auto and auto-daily look at the builds' own line; whole, workdays and share hold nothing here
export function looked(w: UsageWorld, rows: Row[] | null, used: number, weekReset: number, now: number, points: number, rule: Rule): string {
  const mode = budgets.modeOf(rule)
  if (mode === 'calendar') {
    const [p, drop] = watch(w, rows, used, weekReset, now, points, rule)
    return pace(w, used, weekReset, now, p, null, drop, rule)
  }
  if (mode === 'budget' || mode === 'rate' || AUTOS.includes(mode)) {
    const [own, line, work] = watchBuilds(w, rows, used, weekReset, now, mode, rule)
    return pace(w, used, weekReset, now, points, { mode, own, line, rule, work })
  }
  hold(w, null, null)
  return pace(w, used, weekReset, now, 0)
}

// What a wait's words say of the builds' costs: " The builds running still need about 0.5 % and this one about 1.0 %.";
// nothing when neither was given
export const needsWords = (cost: number, running: number) =>
  cost !== 0 || running !== 0 ? ` The builds running still need about ${fixed(running, 1)} % and this one about ${fixed(cost, 1)} %.` : ''

// --gate in workdays and share mode: the wait's words while the week used plus `running` and `cost` is over 100 % less
// `keep` (budget.ts kept), whatever else is set: today's override, the week's last 12 h. `week`: weekNow()'s
// [used, reset], null when it cannot be read (then it never waits)
export function waitKept(week: [number, number] | null, keep: number, cost: number, running: number): string | null {
  if (!week || week[0] + cost + running <= 100 - keep) return null
  return `Build waits for room: ${g(round(week[0], 1))} % of the week is used; ${g(keep)} % is kept for your own work.${needsWords(cost, running)}\n`
}

// Why auto-daily's builds wait, in words: nothing left of the week for them, the week full, or over the day's line
export function autoWhy(gt: budgets.BudgetGate, own: number, used: number, line: Line, keep: number, weekReset: number): string {
  if (used + keep >= 100 || line.perSec <= 0) return `nothing is left for the builds this week; builds wait until ${strftime(weekReset, '%a %H:%M')}.`
  if (gt.full) return `${g(round(used, 1))} % of the week is used; ${g(keep)} % is kept for your own work.`
  return `the builds used ${fixed(own - line.y0, 1)} % today; their line is at ${fixed(gt.line - line.y0, 1)} % ` +
    `(${fixed(line.perSec * budgets.DAY, 1)} % a day: what is left over the time to the reset).`
}

// auto's builds against their curve: "the builds used 12.0 %; their line is at 14.1 % (2.0 % under the calendar)"
export const curveWords = (own: number, lineNow: number, line: Curve, now: number) => `the builds used ${fixed(own, 1)} %; their ` +
  `line is at ${fixed(lineNow, 1)} % (${fixed(curve.calendar(line.at0, line.reset, now) - lineNow, 1)} % under the calendar)`

// --gate in budget, rate, auto and auto-daily mode: the wait's words while the builds' own use plus `running` and `cost`
// is over their line, or the week plus them would pass 100 % (auto-daily: 100 % less the share kept); the week's last
// 12 h never wait, the autos' neither way (no override, no free hours)
export function waitBudget(w: UsageWorld, rows: Row[] | null, used: number, weekReset: number, now: number, mode: string, rule: Rule,
  cost: number, running: number, override: string | null): string | null {
  const [own, line, work] = watchBuilds(w, rows, used, weekReset, now, mode, rule)
  const keep = mode === 'auto-daily' ? budgets.kept(rule, now, weekReset, work?.day, work?.end) : 0
  const gt = budgets.gate(own, used, line, now, buildsOpens(mode, weekReset), cost + running, topOf(mode, rule, now, weekReset, work))
  if (!gt.waits) return null
  const needs = needsWords(cost, running)
  if (AUTOS.includes(mode)) {
    const room = gt.back !== null && used + keep < 100 ? ` Room about ${when(gt.back, now)}.` : ''
    const why = mode === 'auto'
      ? gt.full ? `${g(round(used, 1))} % of the week is used, and the builds would take it past 100 %.` : curveWords(own, gt.line, line as Curve, now) + '.'
      : autoWhy(gt, own, used, line as Line, keep, weekReset)
    return `Build waits for room: ${why}${needs}${room}\n`
  }
  const l = line as Line
  const why = gt.full ? `${g(round(used, 1))} % of the week is used, and the builds would take it past 100 %.`
    : mode === 'rate' ? `the builds used ${fixed(own - l.y0, 1)} % today; their line is at ${fixed(gt.line - l.y0, 1)} % ` +
      `(${g(budgets.number(rule, 'rate'))} % a day from ${fixed(l.y0, 1)} % at ${strftime(l.at0, '%H:%M', l.zone ?? null)}).`
    : `the builds used ${g(round(own, 1))} % of the week, their budget line is at ${fixed(gt.line, 0)} % ` +
      `(${g(budgets.number(rule, 'budget'))} % at the reset).`
  const back = gt.back !== null ? `Room about ${when(gt.back, now)}, n` : 'N'
  return `Build waits for room: ${why}${needs} ${back}o pause from ${strftime(gt.opens, '%a %H:%M')}. ` +
    `Small fixes can go on; the maintainer lifts it for today with: date +%Y-%m-%d > ${override}\n`
}

// A time the gate says: "02:10" today, else "Tue 02:10"
export const when = (at: number, now: number) => strftime(at, localDay(at) === localDay(now) ? '%H:%M' : '%a %H:%M')

// How far the week runs ahead of the line, in % with one decimal: the two numbers shown, one decimal each, taken apart
// (the maintainer, 2026-10-20), so what is said adds up
export const ahead = (used: number, calendar: number) => round(round(used, 1) - round(calendar, 1), 1)

// The week against the line in words: "on pace" (under 0.1 %), "2.3 % ahead" or "3.0 % to spare"
export function side(used: number, calendar: number): string {
  const gap = ahead(used, calendar)
  return Math.abs(gap) < 0.1 ? 'on pace' : `${fixed(Math.abs(gap), 1)} % ${gap > 0 ? 'ahead' : 'to spare'}`
}

// The week's use against the pace line, then the gate's times: "calendar 74 %, 2 % ahead, on pace again about Thu 14:20,
// no pause from Sun 20:00"; after a refill "... ahead since the refill of Wed 10:00, ...". With `builds` (mode, own use,
// their line now, gate.json, the work day and its end in auto-daily: budget.ts), the builds' own use against their line,
// and when it reaches it: "calendar 32 %, 35 % ahead, builds 36.6 % of their 40 %, on pace again about Fri 13:20, ..."; a rate:
// "..., builds 3.1 % of their 4.0 % today (from 2.0 % at 08:00), ..."; auto: "..., builds 3.1 % of their 4.0 % (1.0 %
// under the calendar), on pace again about ..." and from its free moment "..., builds 3.1 % of their 100 % (they have no
// limit until Mon 08:00), ..."; auto-daily: "..., builds 3.1 % of their 4.0 % today (from 2.0 % at 08:00, 1.2 % a day),
// you about 7.6 % a work day, on pace again about ..." and no pause words for the two autos (the dev board reads all of
// them). `drop`: how far the pause line is dropped while waiting for the resume line (calendar mode)
export function pace(w: UsageWorld, used: number, weekReset: number, now: number, points: number, builds: Builds | null = null,
  drop = 0.0, rule: Rule | null = null): string {
  const gt = gate(w, used, weekReset, now, points, 0.0, drop, rule)
  let words = `calendar ${fixed(gt.calendar, 1)} %, ${side(used, gt.calendar)}`
  if (gt.start !== null) words += ` since the refill of ${strftime(gt.start, '%a %H:%M')}`
  let back = gt.back
  if (builds) {
    const { mode, own, line, rule: r, work } = builds
    const b = budgets.gate(own, used, line, now, AUTOS.includes(mode) ? weekReset : gt.opens, 0.0, topOf(mode, r, now, weekReset, work))
    const l = line as Line
    if (mode === 'rate') {
      words += `, builds ${fixed(own - l.y0, 1)} % of their ${fixed(b.line - l.y0, 1)} % today ` +
        `(from ${fixed(l.y0, 1)} % at ${strftime(l.at0, '%H:%M', l.zone ?? null)})`
    } else if (mode === 'auto-daily') {
      words += `, builds ${fixed(own - l.y0, 1)} % of their ${fixed(b.line - l.y0, 1)} % today ` +
        `(from ${fixed(l.y0, 1)} % at ${strftime(l.at0, '%H:%M', l.zone ?? null)}, ${fixed(l.perSec * budgets.DAY, 1)} % a day), ` +
        `you about ${fixed(work!.day, 1)} % a work day`
    } else if (mode === 'auto') {
      const c = line as Curve
      const under = c.free !== null && now >= c.free ? `they have no limit until ${strftime(weekReset, '%a %H:%M')}`
        : `${fixed(gt.calendar - b.line, 1)} % under the calendar`
      words += `, builds ${fixed(own, 1)} % of their ${fixed(b.line, 1)} % (${under})`
    } else {
      words += `, builds ${fixed(own, 1)} % of their ${g(budgets.number(r, 'budget'))} %`
    }
    back = b.back
  }
  if (back !== null) words += `, on pace again about ${strftime(back, '%a %H:%M')}`
  if (builds && AUTOS.includes(builds.mode)) return words   // no pause to speak of: they keep to the reset
  return words + (gt.free ? ", no pause now (the week's last 12 h)" : `, no pause from ${strftime(gt.opens, '%a %H:%M')}`)
}
