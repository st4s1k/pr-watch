// run-queue.sh settings [lane] [--stage plan|build] [--size S|M|L|XL] | [lane] --cloud | testfix --load: a runner's
// session settings from state/sessions.json, as runner/ts/settingsline.ts says them. The runner's worlds read them
// in-process with settingsAt(<tools root>, <args>)
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { settingsLine } from '../settingsline.ts'
import { folders } from '../world.mjs'

export function settingsAt(t, args) {
  let json
  try {
    json = JSON.parse(readFileSync(join(t, 'state', 'sessions.json'), 'utf8'))
  } catch {
    json = undefined                                 // none, or no JSON: the defaults
  }
  return settingsLine(args, json)
}

export const main = (args) => {
  console.log(settingsAt(folders().t, args))
}
