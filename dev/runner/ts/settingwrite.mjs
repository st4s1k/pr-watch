// state/sessions.json's one writer (the maintainer, 2026-10-27: "yes, queue it"): one setting changed in the newest
// file, under a lock, written whole (a temp file, then a rename). The board's presses (run-queue.sh set-setting) and the
// runner's source switch (sources.mjs) both come here, so two changes close together both land.
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { idOf, LANE_IDS } from '../../devboard/hooks/reader/lanetable.ts'
import { bySizeFrom, settingsFrom } from '../../devboard/hooks/reader/sessionsettings.ts'
import { changed } from '../../devboard/hooks/settings.ts'
import { withLock } from './records.mjs'

// The record with each lane's key (not keepLogsDays or bySize) its id
const KEPT = ['keepLogsDays', 'bySize']
const byId = (record) => Object.fromEntries(Object.entries(record).map(([k, v]) => [KEPT.includes(k) ? k : idOf(k), v]))

// The file in the tools root <t> changed by <change>(json, lanes): json the file as it is ({} when none or no JSON),
// lanes the lanes read from it; what it returns is written, each lane under its id once the ids are taken (<ids>: or
// now), read by the id or the old name. The days the logs are kept (keepLogsDays) and By size (bySize) stay
function edit(t, change, ids = false) {
  const file = join(t, 'state', 'sessions.json')
  withLock(file + '.lock', () => {
    let json
    try {
      json = JSON.parse(readFileSync(file, 'utf8'))
    } catch {
      json = undefined                               // none, or no JSON: the defaults
    }
    let written = change(json, settingsFrom(json))
    if (ids || existsSync(join(t, 'state', LANE_IDS))) written = byId(written)
    for (const key of KEPT) if (json?.[key] !== undefined) written[key] ??= json[key]
    writeFileSync(file + '.tmp', JSON.stringify(written, null, 1) + '\n')
    renameSync(file + '.tmp', file)
  })
}

// <lane>'s <part> set to <value> in the tools root <t>'s state/sessions.json (workflows: 'true' or 'false')
export const setSetting = (t, lane, part, value) => edit(t, (json, all) => {
  all[lane] = changed(all[lane], part, value)
  return all
})

// The days the dev logs' archive is kept, <days> (a whole number from 7 to 365: logtable.ts's keepDays)
export const setKeepDays = (t, days) => edit(t, (json, all) => ({ ...all, keepLogsDays: days }))

// The effort an item of <size> (S, M, L or XL) takes, <effort>, in By size's <stage> row (plan or build); always written as
// the two rows, every other cell as it is read (an old flat bySize becomes the Plan row)
export const setBySize = (t, stage, size, effort) => edit(t, (json, all) => {
  const rows = bySizeFrom(json)
  return { ...all, bySize: { ...rows, [stage]: { ...rows[stage], [size]: effort } } }
})

// The file with every lane under its id, as the move to the ids does (laneids.mjs)
export const rekey = (t) => edit(t, (json, all) => all, true)
