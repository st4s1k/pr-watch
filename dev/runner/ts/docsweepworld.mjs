// The docs sweep's world (runner/ts/docsweep.ts), read and written for real: state/.docswept and state/.docswept-all
// (when the last sweep and the last of every page began), the docsweep tool (tools/docsweep.mjs: state/docsweep.json,
// the item it queues) and a Claude session in the clone. Its folders: world.mjs's folders().
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { sessionIn } from './sessionworld.mjs'
import { ageOf, sayer, tool } from './world.mjs'

// The SweepWorld of runner/ts/docsweep.ts
export function docsWorld(f) {
  const swept = join(f.s, '.docswept')
  const sweptAll = join(f.s, '.docswept-all')
  return {
    t: f.t,
    repo: f.repo,
    lane: f.lane,
    sweptAgo: () => ageOf(swept),
    allAgo: () => ageOf(sweptAll),
    swept: (all) => {
      writeFileSync(swept, '')
      if (all) writeFileSync(sweptAll, '')
    },
    begin: () => {
      try {
        return { from: '', upto: '', ...JSON.parse(tool('docsweep', 'begin').out) }
      } catch {
        return { from: '', upto: '' }               // what it printed was no record: every page
      }
    },
    queue: (finished) => tool('docsweep', 'queue', ...(finished ? [] : ['--unfinished'])).out
      || 'docsweep queue said nothing',
    session: sessionIn(f, f.repo),
    say: sayer(f),
  }
}
