// The errors loop's world (runner/ts/errorsloop.ts), read and written for real: runner/errorwatch.py (PR Watch's
// records taken, given back and settled; state/errors.json), a Claude session in ../pr-watch; Stop, Pause, the health
// check and the nap are the waits' (waitsworld.mjs). Its folders: world.mjs's folders().
import { join } from 'node:path'
import { sessionIn } from './sessionworld.mjs'
import { loopWorld, waitsWorld } from './waitsworld.mjs'
import { noRunner, python, pythonLogged } from './world.mjs'

// The ErrorsWorld of runner/ts/errorsloop.ts
export function errorsWorld(given) {
  const f = noRunner(given)
  const ew = join(f.t, 'runner', 'errorwatch.py')
  const waits = waitsWorld(f)
  return {
    ...loopWorld(f),
    t: f.t,
    repo: f.repo,
    red: waits.red,
    take: () => pythonLogged(f.log, ew, '--take').out,   // its errors in queue.log, as from bash
    untake: (ids) => {
      python(ew, '--untake', ...ids)
    },
    settle: (ids) => python(ew, '--settle', ...ids).out,
    session: sessionIn(f, f.repo),
    say: waits.say,
  }
}
