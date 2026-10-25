// run-queue.sh cloud on|off: the cloud master switch the dev board's Settings shows (the maintainer, 2026-10-25): on
// puts state/cloud.on, off takes it away; a runner builds in the cloud only while its source is cloud and this is on
import { setCloud } from '../sources.mjs'
import { folders } from '../world.mjs'

export const main = (args) => {
  if (args[0] !== 'on' && args[0] !== 'off') throw new Error('usage: run-queue.sh cloud on|off')
  setCloud(folders().s, args[0] === 'on')
}
