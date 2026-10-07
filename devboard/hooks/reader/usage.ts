// Usage against the gate, and the runners' pause. The usage numbers are usage/usage.py's second line (the 5 h window,
// the week, the calendar), run at most once a minute and kept in state/.progress-usage between: its numbers move
// slower than the board reads; the gate is state/gate.json.
import type { Pause, Usage } from '../model.ts'
import { hm, iso } from './clock.ts'
import { asRecord, readJson, splitLines, str, type Io } from './io.ts'
import type { Files } from './paths.ts'

const KEEP_MS = 60000

// The runners' pause (run-queue.sh ready): by the maintainer (PAUSED, the board's Pause; it waits for Resume) or by
// the health check (health.json: GitHub, Claude's servers or Claude's login not answering; it goes on by itself once
// green); null when neither. A health.json older than 5 min (the health loop off) says nothing
export async function held(io: Io, f: Files): Promise<Pause | null> {
  const h = asRecord(await readJson(io, f.health))
  const at = iso(h.at)
  const fresh = !!at && (io.now.getTime() - at.getTime()) / 1000 < 300
  const red = fresh && !h.green && Array.isArray(h.failing) ? h.failing.map(String) : []
  const paused = await io.read(f.paused)
  if (paused !== null) return { by: 'you', since: paused.trim().slice(11, 16) || hm(io.now), waiting_for: red }
  return red.length ? { by: 'network', since: str(h.red_since).slice(11, 16), waiting_for: red } : null
}

// usage.py's line: the one kept when younger than a minute, else a new one
async function usageLine(io: Io, f: Files) {
  const kept = f.at('.progress-usage')
  const stat = await io.stat(kept)
  if (stat && io.now.getTime() - stat.mtimeMs < KEEP_MS) {
    const line = await io.read(kept)
    if (line) return line
  }
  const lines = splitLines((await io.run(['/usr/bin/python3', f.usagePy], 60000)).out.trim())
  const line = lines[1] || ''
  if (line) await io.write(kept, line)
  return line
}

// The week, the 5 h window and the calendar, with the gate's points; null when usage.py gave nothing
export async function usage(io: Io, f: Files): Promise<Usage | null> {
  const line = await usageLine(io, f)
  const m = /(\d+) % of this 5 h window(?: \(([^)]*)\))?.*?(\d+) % of the week(?: \(resets ([^)]*)\))?/.exec(line)
  if (!m) return null
  const calendar = /calendar (\d+) %, (on pace|\d+ (?:points|%) (?:ahead|behind))/.exec(line)
  const rule = asRecord(await readJson(io, f.gate))
  const points = typeof rule.points === 'number' ? rule.points : 15
  const on = typeof rule.points === 'number' ? rule.on !== false : true
  return { window: Number(m[1]), window_resets: (m[2] || '').replace('resets ', ''), week: Number(m[3]), week_resets: m[4] || '',
    calendar: calendar ? Number(calendar[1]) : null, pace: calendar ? calendar[2]! : '', gate_points: points, gate_on: on,
    gate_open_from_used: 100 - points,             // usage.py: the gate is off once the week reaches 100 - points
    estimated: line.includes('≈') }
}
