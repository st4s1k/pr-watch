// run-queue.sh set-setting <runner|bugs|testfix|tools> <part> [value]: one runner setting changed in state/sessions.json
// (runner/ts/settingwrite.mjs, the file's one writer); the dev board's presses run it. Part: plan.model, plan.effort,
// build.model, build.effort, workflows (true or false) or source.
import { setSetting } from '../settingwrite.mjs'
import { folders } from '../world.mjs'

const LANES = { runner: '', bugs: 'bugs', testfix: 'testfix', tools: 'tools' }
const PARTS = ['plan.model', 'plan.effort', 'build.model', 'build.effort', 'workflows', 'source']

export const main = (args) => {
  const [runner = '', part = '', value] = args
  if (!Object.hasOwn(LANES, runner) || !PARTS.includes(part) || (part !== 'workflows' && !value)) {
    throw new Error('usage: run-queue.sh set-setting <runner|bugs|testfix|tools> <' + PARTS.join('|') + '> [value]')
  }
  setSetting(folders().t, LANES[runner], part, value)
}
