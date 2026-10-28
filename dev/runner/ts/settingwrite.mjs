// state/sessions.json's one writer (the maintainer, 2026-10-27: "yes, queue it"): one setting changed in the newest
// file, under a lock, written whole (a temp file, then a rename). The board's presses (run-queue.sh set-setting) and the
// runner's source switch (sources.mjs) both come here, so two changes close together both land.
import { mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { settingsFrom } from '../../devboard/hooks/reader/sessionsettings.ts'
import { changed } from '../../devboard/hooks/settings.ts'

const WAIT_MS = 10000                                // longest wait for the lock
const STALE_MS = 30000                               // a lock older than this is left from a crash

const sleep = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms)

// <fn> run holding the lock folder <dir>; waits for another holder, takes over a stale lock
function locked(dir, fn) {
  const start = Date.now()
  for (;;) {
    try {
      mkdirSync(dir)
      break
    } catch (err) {
      if (err.code !== 'EEXIST') throw err
      let age = 0
      try {
        age = Date.now() - statSync(dir).mtimeMs
      } catch {
        continue                                     // gone meanwhile: take it
      }
      if (age > STALE_MS) rmSync(dir, { recursive: true, force: true })
      else if (Date.now() - start > WAIT_MS) throw new Error('state/sessions.json is locked by another writer')
      else sleep(20)
    }
  }
  try {
    return fn()
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

// <lane>'s <part> set to <value> in the tools root <t>'s state/sessions.json (workflows: 'true' or 'false')
export function setSetting(t, lane, part, value) {
  const file = join(t, 'state', 'sessions.json')
  locked(file + '.lock', () => {
    let json
    try {
      json = JSON.parse(readFileSync(file, 'utf8'))
    } catch {
      json = undefined                               // none, or no JSON: the defaults
    }
    const all = settingsFrom(json)
    all[lane] = changed(all[lane], part, value)
    writeFileSync(file + '.tmp', JSON.stringify(all, null, 1) + '\n')
    renameSync(file + '.tmp', file)
  })
}
