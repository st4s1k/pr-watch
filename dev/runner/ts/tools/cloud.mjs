// run-queue.sh cloud on|off: the cloud master switch the dev board's Settings shows (the maintainer, 2026-10-25): on
// puts state/cloud.on, off takes it away; a runner builds in the cloud only while its source is cloud and this is on
import { setCloud } from '../sources.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: 'on|off',
  help: "the cloud master switch of the board's Settings (the maintainer, 2026-10-25): on puts state/cloud.on, off takes it away.\n" +
    'A runner builds in the cloud only while its source is cloud and this is on.',
}

export const main = (args) => {
  if (args[0] !== 'on' && args[0] !== 'off') throw new Error(`usage: run-queue.sh cloud ${USAGE.args}`)
  setCloud(folders().s, args[0] === 'on')
}
