// A system the daily run of the three systems found red on main's head, read from queue.log's lines of the last day:
// "[rust] systems abc1234: fails on windows, linux" (runner/ts/systems.ts, once a sha). The maintainer, 2026-10-29: "I
// wanna see as much progress as possible on mac first": news for the Notifications card, no fix item queued. One row
// for each system and sha, however many lines say it.
import type { RedSystem } from '../model.ts'
import { stamp } from './clock.ts'

const RED = /^(?:\[\w+\] )?systems (\w{7}): fails on (.+)$/

export function redSystems(log: string[], now: Date): RedSystem[] {
  const since = now.getTime() - 24 * 3600000
  const out: RedSystem[] = []
  for (const l of log) {
    const at = stamp(l)
    const m = at && at.getTime() > since ? RED.exec(l.slice(17)) : null
    for (const system of m ? m[2]!.split(', ') : []) {
      if (!out.some((o) => o.system === system && o.sha === m![1])) out.push({ system, sha: m![1]!, time: l.slice(0, 16) })
    }
  }
  return out
}
