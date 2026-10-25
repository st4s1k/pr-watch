// run-queue.sh source <runner|bugs|testfix|tools> <subscription|api|cloud>: what a runner's sessions run on, as the dev
// board's Settings radio sets it (the maintainer, 2026-10-25); "runner" is the feature runner
import { setSource } from '../sources.mjs'
import { folders } from '../world.mjs'

const LANES = { runner: '', bugs: 'bugs', testfix: 'testfix', tools: 'tools' }
const SOURCES = ['subscription', 'api', 'cloud']

export const main = (args) => {
  const [runner = '', source = ''] = args
  if (!Object.hasOwn(LANES, runner) || !SOURCES.includes(source)) {
    throw new Error('usage: run-queue.sh source <runner|bugs|testfix|tools> <subscription|api|cloud>')
  }
  setSource(folders().t, LANES[runner], source)
}
