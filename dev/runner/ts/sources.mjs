// What each runner's sessions run on (the maintainer, 2026-10-25: "global and granular control over usage sources"):
// a runner's pick in state/sessions.json (subscription, api or antigravity; runner/ts/settingsline.ts says what
// counts); the master switches: the API one apicredit.mjs, Antigravity's antigravity.mjs
import { setSetting } from './settingwrite.mjs'

// <lane>'s source set in the tools root <t>'s state/sessions.json (settingwrite.mjs, the file's one writer)
export const setSource = (t, lane, source) => setSetting(t, lane, 'source', source)
