// The gate's choices, "Builds may use …" (the maintainer, 2026-10-15: "maybe a dropdown with usage modes ... put them
// together somehow beautifully", then "yes" to mockups/usage-onemode): gate.json's "mode", and the numbers each choice
// keeps. usage/budget.ts takes its mapping of an older gate.json, the defaults, the work days and the day's start from here. Pure, no $.
import type { GateMode, Usage } from '../model.ts'

export const MODES: GateMode[] = ['auto', 'auto-daily', 'whole', 'workdays', 'share', 'calendar', 'budget', 'rate']   // the menu's order: auto first
export const DEFAULTS = { keepDay: 8, keep: 20, budget: 40, rate: 5,   // each choice's number before gate.json has one
  start: 5, under: 5, pauseStart: 2, corner: 1, freeDay: 5, freeHour: 17,
  dayEnd: 18 }                                          // your usual end of day, hours, until workday.ts has learned it
const WORK_DAYS = 5                                    // Mon-Fri: getDay() 1 to 5

const isNumber = (v: unknown): v is number => typeof v === 'number' && !Number.isNaN(v)

// gate.json's mode: a valid "mode" wins; else an older file's words: "budget" a number: budget; "on" not false:
// calendar; "keep" a number and "keep_on" not false: share; else whole. Nothing rewrites the file: the first write of
// the board adds "mode"
export function modeOf(rule: Record<string, unknown>): GateMode {
  if (MODES.includes(rule.mode as GateMode)) return rule.mode as GateMode
  if (isNumber(rule.budget)) return 'budget'
  if (rule.on !== false) return 'calendar'
  return isNumber(rule.keep) && rule.keep_on !== false ? 'share' : 'whole'
}

// gate.json's `key`, `low` to `top`; `fallback` when it has none
export const numberOf = (rule: Record<string, unknown>, key: string, fallback: number, top = 100, low = 0) =>
  (isNumber(rule[key]) ? Math.max(low, Math.min(top, rule[key])) : fallback)

// The work days (Mon-Fri) from today on whose date is before the reset's date, this Mac's time: Thu with a Monday
// reset is Thu and Fri; the reset's own Monday never counts. Today counts until its end hour `end` (the maintainer,
// 2026-10-27: "drop at my usual end of day"), then it starts from tomorrow
function workdays(now: Date, reset: Date, end = DEFAULTS.dayEnd): Date[] {
  const days: Date[] = []
  const last = new Date(reset.getFullYear(), reset.getMonth(), reset.getDate())
  const over = now.getHours() * 3600 + now.getMinutes() * 60 + now.getSeconds() >= Math.ceil(end * 3600)   // whole seconds, as keepsteps.ts places the step
  for (let day = new Date(now.getFullYear(), now.getMonth(), now.getDate() + (over ? 1 : 0)); day < last; day.setDate(day.getDate() + 1)) {
    if (day.getDay() >= 1 && day.getDay() <= WORK_DAYS) days.push(new Date(day))
  }
  return days
}

export const workdaysLeft = (now: Date, reset: Date, end = DEFAULTS.dayEnd) => workdays(now, reset, end).length
// Their names: "Thu, Fri"
export const workdayNames = (now: Date, reset: Date, end = DEFAULTS.dayEnd) =>
  workdays(now, reset, end).map((d) => d.toLocaleDateString('en-US', { weekday: 'short' })).join(', ')

// Whether the builds' line is a day's line from their use at the day's start: the rate's and auto (daily)'s
export const dayLine = (mode: GateMode) => mode === 'rate' || mode === 'auto-daily'

// The latest moment up to `now` at the reset's hour and minute, this Mac's time: where a rate's day starts
export function dayStart(now: Date, reset: Date): Date {
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate(), reset.getHours(), reset.getMinutes())
  if (start > now) start.setDate(start.getDate() - 1)
  return start
}

// The share of the week kept for your own work, %: workdays `keepDay` a work day left, at most 100 (auto (daily) the same,
// its `keepDay` the learned work day); share `keep`; none in the other choices (auto's curve keeps none: it holds the builds back)
export function keptOf(mode: GateMode, keep: number, keepDay: number, now: Date | null, reset: Date | null,
  end = DEFAULTS.dayEnd): number | null {
  if (mode === 'share') return keep
  if (mode !== 'workdays' && mode !== 'auto-daily') return null
  return Math.min(100, keepDay * (now && reset ? workdaysLeft(now, reset, end) : 0))
}

// What the charts read of a choice, in the fields they had before the choices: gate_on is the pause line's (calendar)
// and the builds' own line's (budget, rate, auto, auto (daily)); gate_budget only in budget; gate_keep (the share kept) in
// workdays, share and auto (daily)
export function fieldsOf(mode: GateMode, budget: number, kept: number | null): Pick<Usage, 'gate_on' | 'gate_budget' | 'gate_keep'> {
  return { gate_on: mode === 'calendar' || mode === 'budget' || mode === 'auto' || dayLine(mode), ...(mode === 'budget' ? { gate_budget: budget } : {}),
    ...(kept != null ? { gate_keep: kept } : {}) }
}
