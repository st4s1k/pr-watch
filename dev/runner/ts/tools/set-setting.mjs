// run-queue.sh set-setting <runner|bugs|testfix|tools> <part> [value]: one runner setting changed in state/sessions.json
// (runner/ts/settingwrite.mjs, the file's one writer); the dev board's presses run it. Part: plan.model, plan.effort,
// build.model, build.effort, workflows (true or false) or source. Also `set-setting keep-logs-days <N>`: the days the
// dev logs' archive is kept (a whole number from 7 to 365).
import { RUNNERS } from '../../../devboard/hooks/reader/lanetable.ts'
import { KEEP_DAYS, MAX_DAYS } from '../../../devboard/hooks/reader/logtable.ts'
import { setKeepDays, setSetting } from '../settingwrite.mjs'
import { folders } from '../world.mjs'

const LANES = Object.fromEntries(RUNNERS.map((r) => [r.session, r.env]))   // a runner's name here, its key in sessions.json
const PARTS = ['plan.model', 'plan.effort', 'build.model', 'build.effort', 'workflows', 'source']

export const main = (args) => {
  const [runner = '', part = '', value] = args
  if (runner === 'keep-logs-days') {
    const days = Number(part)
    if (!Number.isInteger(days) || days < KEEP_DAYS || days > MAX_DAYS) {
      throw new Error(`usage: run-queue.sh set-setting keep-logs-days <${KEEP_DAYS} to ${MAX_DAYS}>`)
    }
    return setKeepDays(folders().t, days)
  }
  if (!Object.hasOwn(LANES, runner) || !PARTS.includes(part) || (part !== 'workflows' && !value)) {
    throw new Error('usage: run-queue.sh set-setting <' + Object.keys(LANES).join('|') + '> <' + PARTS.join('|') + '> [value]')
  }
  setSetting(folders().t, LANES[runner], part, value)
}
