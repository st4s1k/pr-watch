// run-queue.sh source: what a runner's sessions run on, as the dev
// board's Settings radio sets it (the maintainer, 2026-10-25); "runner" is the feature runner
import { RUNNERS } from '../../../devboard/hooks/reader/lanetable.ts'
import { SOURCES } from '../../../devboard/hooks/settings.ts'
import { setSource } from '../sources.mjs'
import { folders } from '../world.mjs'

const LANES = Object.fromEntries(RUNNERS.map((r) => [r.session, r.env]))   // a runner's name here, its key in sessions.json

export const USAGE = {
  args: `<${Object.keys(LANES).join('|')}> <${SOURCES.join('|')}>`,
  help: `what a runner's sessions run on, as the board's Settings radio sets it (the maintainer, 2026-10-25); "runner" is the feature runner.`,
}

export const main = (args) => {
  const [runner = '', source = ''] = args
  if (!Object.hasOwn(LANES, runner) || !SOURCES.includes(source)) {
    throw new Error(`usage: run-queue.sh source ${USAGE.args}`)
  }
  setSource(folders().t, LANES[runner], source)
}
