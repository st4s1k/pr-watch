// What each runner's sessions run on (the maintainer, 2026-10-25: "global and granular control over usage sources"):
// a runner's pick in state/sessions.json (subscription, api, cloud or antigravity; runner/ts/settingsline.ts says what
// counts), and the cloud master switch, the flag state/cloud.on (the API one: apicredit.mjs, Antigravity's: antigravity.mjs)
import { rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { setSetting } from './settingwrite.mjs'

// The cloud master switch on (the flag) or off (no flag)
export function setCloud(stateDir, on) {
  const flag = join(stateDir, 'cloud.on')
  if (on) writeFileSync(flag, 'x')
  else rmSync(flag, { force: true })
}

// <lane>'s source set in the tools root <t>'s state/sessions.json (settingwrite.mjs, the file's one writer)
export const setSource = (t, lane, source) => setSetting(t, lane, 'source', source)
