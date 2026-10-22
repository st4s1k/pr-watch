// Why the clone cannot take main, state/live-wait.json {why, behind, since, told}: written at each pass while it waits
// (its `since` kept while it waits), removed once the clone has main. The board shows it (devboard/hooks/reader/
// clonewait.ts); `told` is the why pr-watch-dev heard, so a new why is told once.
import { rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { readText } from './world.mjs'

// The LandWorld's clone-wait parts; <f>: the folders (world.mjs's), <tell>: a line to pr-watch-dev (flowworld.mjs)
export function liveWaitWorld(f, tell) {
  const file = join(f.s, 'live-wait.json')
  const row = () => {
    try {
      return JSON.parse(readText(file))
    } catch {
      return null
    }
  }
  const write = (r) => writeFileSync(file, JSON.stringify(r) + '\n')
  return {
    cloneWaits: (why, behind) => {                  // the wait written; its since (HH:MM) and whether it was told
      const was = row()
      const since = was?.since ?? new Date().toISOString()
      write({ why, behind, since, told: was?.why === why ? (was.told ?? '') : '' })
      const at = new Date(since)
      return { since: `${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`,
        told: was?.why === why && was.told === why }
    },
    cloneTold: () => {
      const r = row()
      if (r) write({ ...r, told: r.why })
    },
    cloneFree: () => rmSync(file, { force: true }),
    tellDev: (line) => tell(line).status === 'sent',
  }
}
