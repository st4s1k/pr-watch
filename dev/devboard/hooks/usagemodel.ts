// The Usage card's data types (reader/usage.ts reads them, gate.ts and the card use them): what builds may use (gate.json's
// mode), the pace line, the week's numbers and the week hour by hour. Pure types, no $. model.ts re-exports them.

// The pace line, this Mac's ISO times: where it starts (the week's start, or a refill: the calendar at 0 %), where it
// ends (the week's reset: 100 %), and when it was read (reader/weekstart.ts)
export type PaceLine = { from: string; to: string; now: string }

// What builds may use (gate.json "mode"; reader/gatemode.ts): the whole week, all but the work days' share, all but a
// fixed share, up to the calendar, their own budget, their own rate, or auto (your learned work day kept, the rest evenly)
export type GateMode = 'whole' | 'workdays' | 'share' | 'calendar' | 'budget' | 'rate' | 'auto'

export type Usage = {
  window: number
  window_resets: string
  week: number
  week_resets: string
  calendar: number | null
  pace: string
  gate_points: number                              // the slack above the pace line (gate.json, 0 by default)
  gate_on?: boolean                                // the pause line or the builds' own line holds (calendar, budget, rate)
  gate_mode?: GateMode                             // what builds may use (gate.json "mode", or an older file's words mapped)
  gate_keep_day?: number                           // the share kept for each work day left, % (8 by default)
  gate_keep_set?: number                           // gate.json's "keep" as set, 20 by default: workdays has gate_keep apart
  gate_rate?: number                               // the rate's % a day (5 by default)
  gate_budget_set?: number                         // gate.json's "budget" as set, 40 by default: gate_budget only in its mode
  gate_rate_from?: number                          // the rate's day: the builds' own use at its start, % of the week (usage.py)
  gate_allowed?: number                            // the rate's line now, % of the week from that start (usage.py)
  gate_auto_day?: number                           // auto: your learned work day, % of the week (usage.py, workday.py)
  gate_auto_rate?: number                          // auto: the builds' rate now, % a day: what is left over the time to the reset
  gate_back?: string                               // usage.py: "Thu 14:20", when the week is on pace again ('' when not ahead)
  gate_opens?: string                              // "Sun 20:00", where the week's last 12 h start: no pause from then
  gate_free?: boolean                              // in the week's last 12 h now: no pause
  gate_gap?: number                                // the resume line under the pause line, in points (gate.json, 5 by default)
  gate_resume?: boolean                            // the resume line's switch (gate.json "resume", on unless false)
  gate_held?: boolean                              // a wait holds: builds go on only under the resume line (state/gate-held.json)
  gate_budget?: number                             // the builds' own budget, % of the week (only in budget mode)
  gate_builds?: number                             // the builds' own use so far, % of the week (usage.py, with a budget)
  gate_keep?: number                               // the share of the week kept for your own work, % (workdays, share and auto)
  gate_next?: { at: number; free: boolean }        // the board's, with a budget: when the next build's room comes, ms (dayroom.ts
  // nextOn; free: only as the week's last 12 h start), the one go-on every view says
  estimated?: boolean
  week_used?: number                               // the live week with its tenths, as the gate reads it (usage.py)
  week_unit?: number                               // M units in 1 % of the week (usage.py's calibration)
  window_unit?: number                             // M units in 1 % of the 5-hour window
  pace_line?: PaceLine                             // where the calendar is 0 % and 100 %, and the read's time
  series?: WeekSeries                              // the week hour by hour, read while the pane is open
}

// The week hour by hour (usage.py --series): each point's x in % of the week's time from its start (Monday to Monday)
// and y in % of the week used, the last one now; where the pace line starts (a refill, else 0) and the week's last
// 12 h, in the same %; each day's name from the start; when the week started (ISO), for the Day view's hours; the
// builds' own use at the same x, and PR Watch's so far, in % (usage/builds.py)
export type WeekSeries = { points: [number, number][]; from: number; opens: number; days: string[]; start?: string
  builds?: [number, number][]; prwatch?: number }
