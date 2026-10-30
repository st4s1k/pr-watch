// run-queue.sh antigravity on|off: the Antigravity master switch the dev board's Settings shows (the maintainer,
// 2026-10-30): on puts state/antigravity.on and takes state/antigravity-until away (try now), off takes the flag away; a
// runner's sessions run on Antigravity only while its source is antigravity, this is on and no refusal wait runs
import { setAntigravity } from '../antigravity.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: 'on|off',
  help: "the Antigravity master switch of the board's Settings (the maintainer, 2026-10-30): on puts state/antigravity.on and ends a\n" +
    'refusal wait, off takes the flag away. A runner uses Antigravity only while its source is antigravity and this is on.',
}

export const main = (args) => {
  if (args[0] !== 'on' && args[0] !== 'off') throw new Error(`usage: run-queue.sh antigravity ${USAGE.args}`)
  setAntigravity(folders().s, args[0] === 'on')
}
