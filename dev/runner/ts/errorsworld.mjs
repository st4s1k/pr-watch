// The errors loop's world (runner/ts/errorsloop.ts), read and written for real: tools/errorwatch.mjs (PR Watch's
// records taken, given back and settled; state/errors.json), a Claude session in ../pr-watch; Stop, Pause, the health
// check and the nap are the waits' (waitsworld.mjs). Its folders: world.mjs's folders().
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
    session: sessionIn(f, f.repo),
    say: waits.say,
  }
}
