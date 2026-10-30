// Usage against the gate, and the runners' pauses. The usage numbers are run-queue.sh usage's second line (usage/usage.ts:
// the 5 h window, the week, the pace line and the gate's times), run at most once a minute and kept in state/.progress-usage
// between: its numbers move slower than the board reads; read again at once when gate.json changed after it (its times
// follow the points). For Ghostty's chart, the week every 15 minutes (usage --series, kept so in state/.progress-series).
// The gate is state/gate.json; a wait that holds until the resume line, state/gate-held.json (usage --gate writes it).
// With gate.json's mode budget, rate, auto or auto-daily (the builds' own line, usage/budget.ts) usage says the builds' use
// ("builds 36.6 % of their 40 %"; a rate: "builds 3.1 % of their 4.0 % today (from 2.0 % at 08:00)"; auto-daily: "... (from
// 2.0 % at 08:00, 1.2 % a day), you about 7.6 % a work day"; auto: "builds 3.1 % of their 4.0 % (1.0 % under the calendar)")
// and when their line reaches it ("on pace again about"), and the series their course beside the week's. Auto (daily)'s
// pieces are state/gate-pieces.json (usage/pieces.ts), this week's only. The mode and its numbers: gatemode.ts.
// The window's read (kept) runs no usage: it takes the kept lines whatever their age (board-window/src/slow.rs keeps them).
import type { GatePiece, LanePauses, Pause, PauseAts, Usage, WeekSeries } from '../model.ts'
import { hm, iso, isoSeconds } from './clock.ts'
import { asRecord, readJson, replace, splitLines, str, type Io } from './io.ts'
import type { Files } from './paths.ts'
import { ALL, oldPauseAt } from './holds.ts'
import { readHolds } from './holdsread.ts'
import { laneFile, markIn } from './lanestate.ts'
import { idOf, LANE_IDS } from './lanetable.ts'
import { PAUSE_LANES, RUNNER_PAUSES } from './watchlanes.ts'
import { DEFAULTS, dayLine, fieldsOf, keptOf, modeOf, numberOf } from './gatemode.ts'
import { calibrationOf, paceLine, workdayOf } from './weekstart.ts'

const KEEP_MS = 60000
const SAME_RESET_MS = 3600000                          // the same weekly reset, give or take its seconds (usage/pieces.ts)
export const GAP = 5                                   // the resume line's gap when gate.json says none (usage.ts's GAP)

// The runners' pause (run-queue.sh ready): by the maintainer (the top Pause in the holds; it waits for Resume) or by
// the health check (health.json: GitHub, Claude's servers or Claude's login not answering; it goes on by itself once
// green); null when neither. A health.json older than 5 min (the health loop off) says nothing
export async function held(io: Io, f: Files): Promise<Pause | null> {
  const h = asRecord(await readJson(io, f.health))
  const at = iso(h.at)
  const fresh = !!at && (io.now.getTime() - at.getTime()) / 1000 < 300
  const red = fresh && !h.green && Array.isArray(h.failing) ? h.failing.map(String) : []
  const paused = (await readHolds(io, f)).holds.paused[ALL]
  if (paused !== undefined) return { by: 'you', since: paused.slice(11, 16) || hm(io.now), waiting_for: red }
  return red.length ? { by: 'network', since: str(h.red_since).slice(11, 16), waiting_for: red } : null
}

// Each runner paused by you on its own (its In flight card's Pause): since when
export async function lanePauses(io: Io, f: Files): Promise<LanePauses> {
  const paused: LanePauses = {}
  const { holds } = await readHolds(io, f)
  for (const lane of PAUSE_LANES) {
    const since = holds.paused[idOf(lane)]
    if (since !== undefined) paused[lane] = since.slice(11, 16) || hm(io.now)
  }
  return paused
}

// Each runner's "pause here" (the lane's own mark, the board's ‖ on a queue's row): the title it waits before
export async function pauseAts(io: Io, f: Files): Promise<PauseAts> {
  const at: PauseAts = {}
  const moved = (await io.read(f.at(LANE_IDS))) !== null   // the files are named by the ids
  for (const lane of RUNNER_PAUSES) {
    const title = (markIn(await io.read(f.at(laneFile(lane, moved))), 'pause-here') || ((await io.read(f.at(oldPauseAt(lane)))) ?? '')).trim()
    if (title) at[lane] = title
  }
  return at
}

// What run-queue.sh usage says with `args`, the part `pick` takes: the one kept in state/<name> when younger than a
// minute (and than gate.json), else a new one, written whole (another session may read it)
async function keptRun(io: Io, f: Files, name: string, args: string[], pick: (out: string) => string, keptOnly = false) {
  const kept = f.at(name)
  if (keptOnly) return (await io.read(kept)) ?? ''
  const stat = await io.stat(kept)
  const gate = await io.stat(f.gate)
  if (stat && io.now.getTime() - stat.mtimeMs < KEEP_MS && !(gate && gate.mtimeMs > stat.mtimeMs)) {
    const said = await io.read(kept)
    if (said) return said
  }
  const said = pick((await io.run([f.runQueue, 'usage', ...args], 60000)).out.trim())
  if (said) await replace(io, kept, said)
  return said
}

// The week hour by hour; nothing when usage.ts gave none or something else
async function seriesOf(io: Io, f: Files, keptOnly: boolean): Promise<Pick<Usage, 'series'>> {
  try {
    const s = JSON.parse(await keptRun(io, f, '.progress-series', ['--series'], (out) => out, keptOnly) || '{}') as Partial<WeekSeries>
    const ok = Array.isArray(s.points) && s.points.length > 0 && typeof s.from === 'number' && typeof s.opens === 'number'
      && Array.isArray(s.days) && s.days.length === 7
    if (!ok) return {}
    const { builds, prwatch, ...week } = s as WeekSeries
    return { series: { ...week, ...(Array.isArray(builds) && builds.length ? { builds } : {}),
      ...(typeof prwatch === 'number' || (Array.isArray(prwatch) && prwatch.length) ? { prwatch } : {}) } }
  } catch (err) {
    return {}
  }
}

// The week (and its tenths when usage.ts says them), the 5 h window and the pace line, with the gate's points (0 when
// gate.json has none) and its times, and with `series` the week every 15 minutes; null when usage.ts gave nothing. With a
// calibration, where the pace line starts and ends, for the time builds go on again (gate.ts)
export async function usage(io: Io, f: Files, series = false, keptOnly = false): Promise<Usage | null> {
  const line = await keptRun(io, f, '.progress-usage', [], (out) => splitLines(out)[1] || '', keptOnly)
  const m = /(\d+) % of this 5 h window(?: \(([^)]*)\))?.*?(\d+) % of the week(?: \(resets ([^)]*)\))?/.exec(line)
  if (!m) return null
  const calendar = /calendar (\d+(?:\.\d+)?) %, (on pace|\d+(?:\.\d+)? (?:points|%) (?:ahead|behind|to spare))/.exec(line)
  const rule = asRecord(await readJson(io, f.gate))
  const points = typeof rule.points === 'number' ? rule.points : 0
  const mode = modeOf(rule)
  const gap = typeof rule.gap === 'number' && rule.gap >= 0 ? rule.gap : GAP
  const holds = iso(asRecord(await readJson(io, f.at('gate-held.json'))).week_reset)   // a wait of this week holds
  const time = (words: string) => new RegExp(words + ' (\\w+ \\d\\d:\\d\\d)').exec(line)?.[1] || ''
  const tenths = /(\d+\.\d) % with this Mac's use since it reached/.exec(line)   // the shown % stays whole
  const builds = /builds (\d+(?:\.\d+)?) % of their/.exec(line)
  const [budget, keep, keepDay, rate] = [numberOf(rule, 'budget', DEFAULTS.budget), numberOf(rule, 'keep', DEFAULTS.keep),
    numberOf(rule, 'keep_day', DEFAULTS.keepDay), numberOf(rule, 'rate', DEFAULTS.rate)]
  const daily = mode === 'auto-daily'
  const said = daily ? /you about (\d+(?:\.\d+)?) % a work day/.exec(line)?.[1] : undefined   // auto: your learned work day, as
  const file = asRecord(await readJson(io, workdayOf(f)))
  const [kept, end] = [file.day, file.end]                                                     // it says it, else the last one it kept (the menu)
  const day = said != null ? Number(said) : typeof kept === 'number' ? kept : undefined
  const autoRate = daily ? /, (\d+(?:\.\d+)?) % a day\)/.exec(line) : null            // and the builds' rate now
  const pace_line = (await lineOf(io, f)).pace_line
  const [now, reset] = [pace_line ? iso(pace_line.now) : null, pace_line ? iso(pace_line.to) : null]   // work days count from now to the reset
  const from = dayLine(mode) ? /from (\d+(?:\.\d+)?) % at/.exec(line) : null     // a rate's day: its start's use, and its line now
  const allowed = dayLine(mode) ? /of their (\d+(?:\.\d+)?) % today/.exec(line) : null
  return { window: Number(m[1]), window_resets: (m[2] || '').replace('resets ', ''), week: Number(m[3]), week_resets: m[4] || '',
    calendar: calendar ? Number(calendar[1]) : null, pace: calendar ? calendar[2]! : '', gate_points: points, gate_mode: mode,
    ...fieldsOf(mode, budget, keptOf(mode, keep, daily ? day ?? DEFAULTS.keepDay : keepDay, now, reset, typeof end === 'number' ? end : DEFAULTS.dayEnd)), gate_keep_day: keepDay, gate_keep_set: keep, gate_rate: rate, ...curveNumbers(rule),
    gate_budget_set: budget, ...(from ? { gate_rate_from: Number(from[1]) } : {}),
    ...(allowed ? { gate_allowed: Number(allowed[1]) } : {}), ...(day != null ? { gate_auto_day: day } : {}), ...(typeof end === 'number' ? { gate_day_end: end } : {}),
    ...(autoRate ? { gate_auto_rate: Number(autoRate[1]) } : {}),
    gate_gap: gap, gate_resume: rule.resume !== false, gate_held: !!holds && holds.getTime() > io.now.getTime(),
    gate_back: time('on pace again about'), gate_opens: time('no pause from'), gate_free: line.includes('no pause now'),
    estimated: line.includes('≈'), ...(tenths ? { week_used: Number(tenths[1]) } : {}), ...(builds ? { gate_builds: Number(builds[1]) + (from ? Number(from[1]) : 0) } : {}),   // a rate's is today's: from the day's start on
    ...(daily ? await piecesOf(io, f, reset, pace_line ? iso(pace_line.from) : null) : {}), ...await unitsOf(io, f), ...(pace_line ? { pace_line } : {}), ...(series ? await seriesOf(io, f, keptOnly) : {}) }
}

// The curves' numbers of gate.json (curve.ts), each its default when it has none
function curveNumbers(rule: Record<string, unknown>): Pick<Usage, 'gate_start' | 'gate_under' | 'gate_pause_start' | 'gate_corner' | 'gate_free_day' | 'gate_free_hour'> {
  return { gate_start: numberOf(rule, 'start', DEFAULTS.start), gate_under: numberOf(rule, 'under', DEFAULTS.under),
    gate_pause_start: numberOf(rule, 'pause_start', DEFAULTS.pauseStart), gate_corner: numberOf(rule, 'corner', DEFAULTS.corner, 1),
    gate_free_day: numberOf(rule, 'free_day', DEFAULTS.freeDay, 7, 1), gate_free_hour: numberOf(rule, 'free_hour', DEFAULTS.freeHour, 23) }
}

// Auto (daily)'s pieces of this week (state/gate-pieces.json, usage/pieces.ts), each slope in % a day; none of another week
async function piecesOf(io: Io, f: Files, reset: Date | null, start: Date | null): Promise<Pick<Usage, 'gate_pieces'>> {
  const kept = asRecord(await readJson(io, f.at('gate-pieces.json')))
  const [week, from] = [iso(kept.week_reset), iso(kept.start)]    // of this week and this start of the line (a refill starts it again)
  if (!reset || !start || !week || !from || !Array.isArray(kept.pieces)) return {}
  if (Math.abs(week.getTime() - reset.getTime()) >= SAME_RESET_MS || Math.abs(from.getTime() - start.getTime()) >= SAME_RESET_MS) return {}
  const pieces: GatePiece[] = []
  for (const p of kept.pieces) {
    const [at, y0, perSec] = [asRecord(p).at, asRecord(p).y0, asRecord(p).per_sec]
    if (iso(at) && typeof y0 === 'number' && typeof perSec === 'number') pieces.push({ at: String(at), y0, per_day: perSec * 86400 })
  }
  return pieces.length ? { gate_pieces: pieces } : {}
}

// M units in 1 % of the week and of the 5-hour window, from usage.ts's calibration next to it (what /usage last said);
// none when not calibrated
async function unitsOf(io: Io, f: Files): Promise<Pick<Usage, 'week_unit' | 'window_unit'>> {
  const cal = asRecord(await readJson(io, calibrationOf(f)))
  const unit = (per: unknown) => (typeof per === 'number' && per > 0 ? per / 1e6 : undefined)
  const week = unit(cal.week_per_pct), window = unit(cal.window_per_pct)
  return { ...(week ? { week_unit: week } : {}), ...(window ? { window_unit: window } : {}) }
}

// The pace line's start and end and the read's time; none when not calibrated
async function lineOf(io: Io, f: Files): Promise<Pick<Usage, 'pace_line'>> {
  const line = await paceLine(io, f)
  return line ? { pace_line: { from: isoSeconds(line.from), to: isoSeconds(line.to), now: isoSeconds(io.now) } } : {}
}
