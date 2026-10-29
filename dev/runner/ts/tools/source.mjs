// run-queue.sh source <runner|bugs|testfix|tools> <subscription|api|cloud>: what a runner's sessions run on, as the dev
// board's Settings radio sets it (the maintainer, 2026-10-25); "runner" is the feature runner
import { RUNNERS } from '../../../devboard/hooks/reader/lanetable.ts'
import { setSource } from '../sources.mjs'
import { folders } from '../world.mjs'

const LANES = Object.fromEntries(RUNNERS.map((r) => [r.session, r.env]))   // a runner's name here, its key in sessions.json
const SOURCES = ['subscription', 'api', 'cloud']

export const main = (args) => {
  const [runner = '', source = ''] = args
  if (!Object.hasOwn(LANES, runner) || !SOURCES.includes(source)) {
    throw new Error('usage: run-queue.sh source <' + Object.keys(LANES).join('|') + '> <subscription|api|cloud>')
  }
  setSource(folders().t, LANES[runner], source)
}
