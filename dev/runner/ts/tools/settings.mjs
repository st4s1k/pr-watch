// run-queue.sh settings [lane] [--stage plan|build] [--size S|M|L|XL] | [lane] --source: a runner's
// session settings from state/sessions.json, as runner/ts/settingsline.ts says them. The runner's worlds read them
// in-process with settingsAt(<tools root>, <args>)
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { agyReady } from '../antigravity.mjs'
import { settingsLine } from '../settingsline.ts'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[lane] [--stage plan|build] [--size S|M|L|XL] | --job <key> | [lane|--job <key>] --source',
  help: "a runner's or a job's session settings from state/sessions.json, as runner/ts/settingsline.ts says them.",
}

export function settingsAt(t, args, pool = 'claude') {
  let json
  try {
    json = JSON.parse(readFileSync(join(t, 'state', 'sessions.json'), 'utf8'))
  } catch {
    json = undefined                                 // none, or no JSON: the defaults
  }
  const on = (flag) => existsSync(join(t, 'state', flag))   // the master switches
  return settingsLine(args, json, { api: on('api-key.on'), agy: agyReady(join(t, 'state'), new Date(), pool) })
}

// The lane runs on Antigravity (its pick, the switch on, no refusal wait ahead): the usage gate does not hold it
export const agyOnAt = (t, lane) => settingsAt(t, [lane, '--source']) === 'antigravity'

export const main = (args) => {
  console.log(settingsAt(folders().t, args))
}
