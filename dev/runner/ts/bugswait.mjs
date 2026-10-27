// The Bugs queue's size for the feature runner (bugswait.ts), read for real: the item files in bugs/ on origin/queue,
// fetched fresh at each look; the count for the board's heading in state/.queue-bugs-wait (gone when none).
// A look that fails (offline, no queue folder here) says what the last look said.
import { rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import * as queuedir from './queuedir.mjs'

let last = 0                                        // the count of the last look that worked

// The items in bugs/ on origin/queue now
export function bugsQueued() {
  queuedir.locked(() => queuedir.git(['fetch', '-q', 'origin', queuedir.BRANCH]))
  const listed = queuedir.git(['ls-tree', '--name-only', `origin/${queuedir.BRANCH}`, 'bugs/'])
  if (listed.status) return last
  last = listed.stdout.split('\n').filter((n) => /\.(item|json)$/.test(n)).length
  return last
}

// What the feature runner's two worlds (build and ship) have of this: its lane only, no other runner asks
// BUILD_NOW=1: the ship of a build-now item (buildnow.ts) is not held for Bugs
export const bugsWorld = (f) => (f.lane ? {} : {
  bugsQueued: () => (process.env.BUILD_NOW === '1' ? 0 : bugsQueued()),
  markBugs: (n) => {
    const file = join(f.s, '.queue-bugs-wait')
    if (n) writeFileSync(file, `${n}\n`)
    else rmSync(file, { force: true })
  },
})
