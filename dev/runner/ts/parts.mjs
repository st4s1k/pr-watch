// The runner's parts one by one, by node (node runner/ts/cli.mjs <part> <args>): for a hand run and the tests. Each: its
// arguments as its usage says them (<needed>, [not needed]); help says what it does (run-queue.sh help prints it); run gives its exit status (none: 0).
import { hold } from './hold.ts'
import { lockWorld } from './lockworld.mjs'
import { nap, ready } from './waits.ts'
import { waitsWorld } from './waitsworld.mjs'
import { folders } from './world.mjs'

const f = folders()

// A value its usage names that is not one of them: said how, exit status 2
const wrong = (usage) => {
  console.error(`usage: node cli.mjs ${usage}`)
  return 2
}

export const PARTS = {
  ready: { args: '[file]',
    help: 'returns once a Claude session may start (no pause, no stop, health green), or that file came.',
    run: ([file = '']) => {
      ready(waitsWorld(f), file, f.held)
    } },
  nap: { args: '<seconds> [file]',
    help: 'sleeps that many seconds; that file ends it early.',
    run: ([seconds, file = '']) => {
      if (!/^\d+$/.test(seconds)) return wrong('nap <seconds> [file]')
      nap(waitsWorld(f), Number(seconds), file)
    } },
  hold: { args: '<lock folder> <pid> [what]',
    help: 'returns once that lock is held for that pid.',
    run: ([lock, pid, what = 'step by hand']) => {
      hold(lockWorld(f), lock, pid, { who: f.who, what, next: `takes its ${what}` })
    } },
}
