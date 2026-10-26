// The errors loop's world (runner/ts/errorsloop.ts), read and written for real: tools/errorwatch.mjs (PR Watch's
// records and the runners' own errors taken, given back and settled; state/errors.json), a Claude session in ../pr-watch,
// one line to the dev chat per decided record; Stop, Pause, the health
// check and the nap are the waits' (waitsworld.mjs). Its folders: world.mjs's folders().
import { tellSession } from './flowworld.mjs'
import { sessionIn } from './sessionworld.mjs'
import { loopWorld, waitsWorld } from './waitsworld.mjs'
import { noRunner, tool, toolLogged } from './world.mjs'

// The ErrorsWorld of runner/ts/errorsloop.ts
export function errorsWorld(given) {
  const f = noRunner(given)
  const waits = waitsWorld(f)
  return {
    ...loopWorld(f),
    t: f.t,
    repo: f.repo,
    red: waits.red,
    take: () => toolLogged(f.log, 'errorwatch', '--take').out,   // its errors in queue.log, as from bash
    untake: (ids) => {
      tool('errorwatch', '--untake', ...ids)
    },
    settle: (ids) => tool('errorwatch', '--settle', ...ids).out,
    lines: (ids) => tool('errorwatch', '--lines', ...ids).out.split('\n').filter(Boolean),
    tell: (line) => {
      const { status, why } = tellSession('pr-watch-dev', line, f.s)
      if (status !== 'sent') waits.say('dev chat not told: ' + why)
    },
    session: sessionIn(f, f.repo),
    say: waits.say,
  }
}
