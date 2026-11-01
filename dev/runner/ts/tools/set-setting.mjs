// run-queue.sh set-setting: one runner setting changed in state/sessions.json
// (runner/ts/settingwrite.mjs, the file's one writer); the dev board's presses run it. Part: plan.model, plan.effort,
// build.model, build.effort, workflows (true or false) or source. Also `set-setting keep-logs-days <N>`: the days the
// dev logs' archive is kept (a whole number from 7 to 365). And `set-setting by-size <plan|build> <S|M|L|XL> <effort>`: the
// effort an item of that size takes in the Plan or Build row (low, medium, high, xhigh or max).
import { join } from 'node:path'
import { RUNNERS } from '../../../devboard/hooks/reader/lanetable.ts'
import { KEEP_DAYS, MAX_DAYS } from '../../../devboard/hooks/reader/logtable.ts'
import { whoIs } from '../control.ts'
import { bySizeFrom, SIZES, settingsFrom } from '../../../devboard/hooks/reader/sessionsettings.ts'
import { setBySize, setKeepDays, setSetting } from '../settingwrite.mjs'
import { folders, readJson, sayer } from '../world.mjs'

const LANES = Object.fromEntries(RUNNERS.map((r) => [r.session, r.env]))   // a runner's name here, its key in sessions.json
const STAGES = ['plan', 'build']
const PARTS = ['plan.model', 'plan.effort', 'build.model', 'build.effort', 'workflows', 'source']

export const USAGE = {
  args: `<${Object.keys(LANES).join('|')}> <${PARTS.join('|')}> [value] | keep-logs-days <${KEEP_DAYS} to ${MAX_DAYS}> | by-size <${STAGES.join('|')}> <${SIZES.join('|')}> <effort>`,
  help: "one runner setting changed in state/sessions.json (the board's presses run it); workflows takes true or false.\n" +
    "keep-logs-days: the days the logs' archive is kept.\nby-size: the effort an item of that size takes in the Plan or Build row (low, medium, high, xhigh or max).",
}

// A lane's part as the file holds it now: 'plan.model' is the plan stage's model, 'workflows' on or off
const valueOf = (t, lane, part) => {
  const lanes = settingsFrom(readJson(join(t, 'state', 'sessions.json')))[lane]
  const v = part.split('.').reduce((o, k) => o?.[k], lanes)
  return typeof v === 'boolean' ? (v ? 'on' : 'off') : String(v)
}

// queue.log: the setting's name and what it was and is, and who changed it (the maintainer, 2026-10-27: "Queue it")
const said = (name, was, now) => {
  if (was !== now) sayer(folders())(`setting: ${name}: ${was} → ${now}, ${whoIs({ board: process.env.PRW_BY === 'board' })}`)
}

export const main = (args) => {
  const [runner = '', part = '', value, last] = args
  if (runner === 'keep-logs-days') {
    const days = Number(part)
    if (!Number.isInteger(days) || days < KEEP_DAYS || days > MAX_DAYS) {
      throw new Error(`usage: run-queue.sh set-setting ${USAGE.args}`)
    }
    const was = readJson(join(folders().t, 'state', 'sessions.json'))?.keepLogsDays ?? KEEP_DAYS
    setKeepDays(folders().t, days)
    return said('days the logs are kept', was, days)
  }
  if (runner === 'by-size') {
    const [stage, size, effort] = [part, value, last]   // by-size <stage> <size> <effort>
    if (!STAGES.includes(stage) || !SIZES.includes(size) || bySizeFrom({ bySize: { [stage]: { [size]: effort } } })[stage][size] !== effort) {
      throw new Error(`usage: run-queue.sh set-setting ${USAGE.args}`)
    }
    const was = bySizeFrom(readJson(join(folders().t, 'state', 'sessions.json')))[stage][size]
    setBySize(folders().t, stage, size, effort)
    return said(`by size ${stage} ${size}`, was, effort)
  }
  if (!Object.hasOwn(LANES, runner) || !PARTS.includes(part) || (part !== 'workflows' && !value)) {
    throw new Error(`usage: run-queue.sh set-setting ${USAGE.args}`)
  }
  const t = folders().t
  const was = valueOf(t, LANES[runner], part)
  setSetting(t, LANES[runner], part, value)
  said(`${runner} ${part}`, was, valueOf(t, LANES[runner], part))
}
