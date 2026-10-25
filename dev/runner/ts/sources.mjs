// What each runner's sessions run on (the maintainer, 2026-10-25: "global and granular control over usage sources"):
// a runner's pick in state/sessions.json (subscription, api or cloud; runner/ts/settingsline.ts says what counts),
// and the cloud master switch, the flag state/cloud.on (the API one: apicredit.mjs)
import { readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { settingsFrom } from '../../devboard/hooks/reader/sessionsettings.ts'

// The cloud master switch on (the flag) or off (no flag)
export function setCloud(stateDir, on) {
  const flag = join(stateDir, 'cloud.on')
  if (on) writeFileSync(flag, 'x')
  else rmSync(flag, { force: true })
}

// <lane>'s source set in the tools root <t>'s state/sessions.json, written whole (the board reads it)
export function setSource(t, lane, source) {
  const file = join(t, 'state', 'sessions.json')
  let json
  try {
    json = JSON.parse(readFileSync(file, 'utf8'))
  } catch {
    json = undefined                                 // none, or no JSON: the defaults
  }
  const all = settingsFrom(json)
  all[lane] = { ...all[lane], source }
  writeFileSync(file + '.tmp', JSON.stringify(all, null, 1) + '\n')
  renameSync(file + '.tmp', file)
}
