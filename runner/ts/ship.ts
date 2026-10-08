// A built item shipped (it was run-queue.sh's ship): the parse check (syntax.ts), one fix session when it fails, then
// the push and the release under the ship lock (push.ts); shipping never waits for tests (the tests job tests each
// release). A check that timed out twice on a file stops the ship with no fix session: the runner stops, the
// watchdog's doctor looks. Still failing after the fix session, or a fix session that did not finish: the item is
// parked (park.ts, found by the title its build started with) and the queue goes on. A fix session stopped by the
// account's usage limit is tried again 30 min later, never parked. Pure: the runner's world comes in as a ShipWorld,
// the real one in shipworld.mjs.
import { nameOf } from './names.ts'
import { park, type ParkWorld } from './park.ts'
import { pushAndRelease, type PushWorld } from './push.ts'
import { syntaxCheck, type CheckWorld } from './syntax.ts'

export const LIMIT_WAIT = 1800                      // seconds before the check again after the usage limit
export const NAMED = 3                              // the files a park names, at most

export type ShipWorld = PushWorld & ParkWorld & CheckWorld & {
  dev: string                                       // the build folder: the next item is being built in it
}

// How a ship ended: on main and released, parked (the queue goes on), or stopping (the runner stops)
export type Shipped = 'shipped' | 'parked' | 'stopping'

// The fix session's task, word for word as the bash said it; <fix> and <dev>: the folders' names
export const fixPrompt = (sha: string, log: string, fix: string, dev: string) => `Scripts of commit ${sha} do not ` +
  `parse (log: ${log}). You are a fresh pr-watch session started by the queue runner; nobody is watching. Read ` +
  `WORK.md's Rules for building. The commit is checked out in ../${fix}: fix the syntax there and amend the commit ` +
  `there; run no tests (the tests job tests each release). Do not touch ../${dev}: the next item is being built in ` +
  'it, nor ../pr-watch-dev or ../pr-watch-bugs (the two runners build there). Never end your reply while something ' +
  'of yours runs. End with exactly one last line: READY <full commit sha> fix, or FAILED fix · <why>.'

// <sha> checked, fixed once when it does not parse, pushed and released; <title>: its item's title as its build
// started ('': by its subject)
export async function ship(w: ShipWorld, sha: string, title = ''): Promise<Shipped> {
  for (let fixes = 0; ;) {
    const check = syntaxCheck(w, sha)
    if (check.timedOut) {                           // no syntax error: no fix session
      w.say(`  the parse check timed out on ${check.timedOut}: stopping`)
      return 'stopping'
    }
    if (!check.bad.length) break
    if (fixes >= 1) {
      const why = `it still does not parse after a fix session (${check.bad.slice(0, NAMED).join(' ')}; log ${check.log})`
      if (park(w, sha, why, title)) return 'parked'
      w.say('  still failing after a fix session: stopping')
      return 'stopping'
    }
    fixes++
    w.fixTree(sha)
    const end = await w.session(fixPrompt(sha, check.log, nameOf(w.fix), nameOf(w.dev)), 'fix')
    if (end.result.startsWith('READY')) {
      sha = end.result.split(/\s+/)[1] || sha
      continue
    }
    if (end.limited) {
      w.say('  the usage limit stopped the fix session: the check again in 30 min')
      w.sleep(LIMIT_WAIT)
      fixes = 0
      continue
    }
    const why = `the fix session did not finish (${end.result || 'no result line'}); log ${check.log}`
    return park(w, sha, why, title) ? 'parked' : 'stopping'
  }
  return (await pushAndRelease(w, sha)) ? 'shipped' : 'stopping'
}
