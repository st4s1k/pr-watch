// The Usage card's data types (reader/usage.ts reads them, gate.ts and the card use them): what builds may use (gate.json's
// mode), the pace line, the week's numbers and the week hour by hour. Pure types, no $. model.ts re-exports them.

// The pace line, this Mac's ISO times: where it starts (the week's start, or a refill: the calendar at 0 %), where it
// ends (the week's reset: 100 %), and when it was read (reader/weekstart.ts)
export type PaceLine = { from: string; to: string; now: string }

// What builds may use (gate.json "mode"; reader/gatemode.ts): the whole week, all but the work days' share, all but a
// fixed share, up to the calendar, their own budget, their own rate, auto (a curve under the calendar, free from Fri 17:00:
// curve.ts) or auto (daily: your learned work day kept, the rest evenly, a piece of line for each recalculation)
export type GateMode = 'whole' | 'workdays' | 'share' | 'calendar' | 'budget' | 'rate' | 'auto' | 'auto-daily'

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
  gate_rate_from?: number                          // the rate's day: the builds' own use at its start, % of the week (usage.ts)
  gate_allowed?: number                            // the rate's line now, % of the week from that start (usage.ts)
  gate_auto_day?: number                           // auto (daily): your learned work day, % of the week (usage.ts, workday.ts)
  gate_day_end?: number                            // your usual end of day, hours (workday.ts)
  gate_auto_rate?: number                          // auto (daily): the builds' rate now, % a day: what is left over the time to the reset
  gate_start?: number                              // the curves' numbers (gate.json, curve.ts): the builds' start, % a day (5)
  gate_under?: number                              // the builds' line under the calendar, % (5)
  gate_pause_start?: number                        // the pause line's start, times the calendar's pace (2)
  gate_corner?: number                             // how round the curves' corners are, % (1; 0 is sharp)
  gate_free_day?: number                           // the builds are free from this day, 1 Monday to 7 Sunday (5), ...
  gate_free_hour?: number                          // ... at this hour, this Mac's time (17)
  gate_pieces?: GatePiece[]                        // auto (daily): the week's line in pieces, one per recalculation (state/gate-pieces.json)
  gate_back?: string                               // usage.ts: "Thu 14:20", when the week is on pace again ('' when not ahead)
  gate_opens?: string                              // "Sun 20:00", where the week's last 12 h start: no pause from then
  gate_free?: boolean                              // in the week's last 12 h now: no pause
  gate_gap?: number                                // the resume line under the pause line, in points (gate.json, 5 by default)
  gate_resume?: boolean                            // the resume line's switch (gate.json "resume", on unless false)
  gate_held?: boolean                              // a wait holds: builds go on only under the resume line (state/gate-held.json)
  gate_budget?: number                             // the builds' own budget, % of the week (only in budget mode)
  gate_builds?: number                             // the builds' own use so far, % of the week (usage.ts, with a budget)
  gate_keep?: number                               // the share of the week kept for your own work, % (workdays, share and auto)
  gate_next?: { at: number; free: boolean }        // the board's, with a budget: when the next build's room comes, ms (dayroom.ts
  // nextOn; free: only as the week's last 12 h start), the one go-on every view says
  estimated?: boolean
  week_used?: number                               // the live week with its tenths, as the gate reads it (usage.ts)
  week_unit?: number                               // M units in 1 % of the week (usage.ts's calibration)
  window_unit?: number                             // M units in 1 % of the 5-hour window
  pace_line?: PaceLine                             // where the calendar is 0 % and 100 %, and the read's time
  series?: WeekSeries                              // the week hour by hour, read while the pane is open
}

// One piece of auto (daily)'s line (usage/pieces.ts): where it starts (ISO), its use there, % of the week, and its slope
export type GatePiece = { at: string; y0: number; per_day: number }

// The week hour by hour (usage --series): each point's x in % of the week's time from its start (Monday to Monday)
// and y in % of the week used, the last one now; where the pace line starts (a refill, else 0) and the week's last
// 12 h, in the same %; each day's name from the start; when the week started (ISO), for the Day view's hours; the
// builds' own use and PR Watch's at the same x (usage/builds.ts); an older usage.ts gave PR Watch's as one number
export type WeekSeries = { points: [number, number][]; from: number; opens: number; days: string[]; start?: string
  builds?: [number, number][]; prwatch?: [number, number][] | number }
