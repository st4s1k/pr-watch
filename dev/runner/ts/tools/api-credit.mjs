// run-queue.sh api-credit on|off: the API credit switch the dev board's Settings shows (the maintainer, 2026-10-24):
// on puts state/api-key.on and starts the dollar count in state/api-credit.json, off takes the flag away
import { setSwitch } from '../apicredit.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: 'on|off',
  help: "the API credit switch of the board's Settings (the maintainer, 2026-10-24): on puts state/api-key.on and starts the dollar count\n" +
    'in state/api-credit.json; off takes the flag away.',
}

export const main = (args) => {
  if (args[0] !== 'on' && args[0] !== 'off') throw new Error(`usage: run-queue.sh api-credit ${USAGE.args}`)
  setSwitch(folders().s, args[0] === 'on')
}
