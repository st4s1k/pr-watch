// pastLines: the runner's one reader of a log's past days (the daily step that moves them is Rust's:
// board-window/src/control/logs.rs). Own small readers, not world.mjs: world.mjs reads pastLines.
import { readdirSync, readFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { gunzipSync } from 'node:zlib'
import { ymd } from '../../devboard/hooks/reader/clock.ts'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { KEEP_DAYS, pastNames } from '../../devboard/hooks/reader/logtable.ts'

const text = (path) => {                             // none: ''
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}
const names = (dir) => {                             // none: []
  try {
    return readdirSync(dir)
  } catch {
    return []
  }
}

// <log>'s lines of the kept past days (state/archive/, oldest first: a .gz is read whole, a plain .log as it is), then
// the file's own, which holds today. The stuck-lane clocks and the health rules read it across midnight
export function pastLines(log, now = new Date()) {
  const archive = join(dirname(log), 'archive')
  const base = basename(log).replace(/\.log$/, '') + '-'
  const mine = names(archive).filter((n) => n.startsWith(base) && /^\d{4}-\d{2}-\d{2}\.log(\.gz)?$/.test(n.slice(base.length)))
  const past = pastNames(mine, ymd(now), KEEP_DAYS).map((n) => {
    try {
      const raw = readFileSync(join(archive, n))
      return n.endsWith('.gz') ? gunzipSync(raw).toString('utf8') : raw.toString('utf8')
    } catch {
      return ''                                     // gone meanwhile, or half written
    }
  })
  return [...past.flatMap(splitLines), ...splitLines(text(log))]
}
