// The World of runner/ts/logrotate.ts, for real (the health loop's daily log step), and pastLines: the runner's one
// reader of a log's past days. Own small readers, not world.mjs: world.mjs reads pastLines.
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmdirSync, rmSync, statSync, lstatSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { gunzipSync, gzipSync } from 'node:zlib'
import { ymd, ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { KEEP_DAYS, keepDays, pastNames, STATE_LOGS } from '../../devboard/hooks/reader/logtable.ts'
import { withLock } from './records.mjs'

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
const keepOf = (s) => {
  try {
    return keepDays(JSON.parse(text(join(s, 'sessions.json'))))
  } catch {
    return keepDays(undefined)
  }
}

// Every file under <dir>, with the time it was last written (a link is a file, not followed)
function walk(dir) {
  return names(dir).flatMap((n) => {
    const path = join(dir, n)
    const at = lstatSync(path, { throwIfNoEntry: false })
    if (!at) return []
    return at.isDirectory() ? walk(path) : [{ path, mtimeMs: at.mtimeMs }]
  })
}

// <dir>'s folders with nothing in them removed, the deepest first
function tidyIn(dir) {
  for (const n of names(dir)) {
    const path = join(dir, n)
    if (!lstatSync(path, { throwIfNoEntry: false })?.isDirectory()) continue
    tidyIn(path)
    try {
      rmdirSync(path)                               // refuses a folder with files in it
    } catch { /* not empty */ }
  }
}

export function logRotateWorld(f, now = () => new Date()) {
  const archive = join(f.s, 'archive')
  const marker = join(f.s, '.logs-day')
  const sessions = join(f.t, 'sessions')
  return {
    now,
    keep: () => keepOf(f.s),
    marked: () => text(marker).trim(),
    mark: (day) => writeFileSync(marker, day + '\n'),
    locked: (fn) => withLock(join(f.s, '.logs.lock.d'), fn),
    archive: () => names(archive),
    logs: () => STATE_LOGS.map((name) => ({ name, at: statSync(join(f.s, name), { throwIfNoEntry: false }) }))
      .filter((l) => l.at?.isFile() && l.at.size > 0).map((l) => ({ name: l.name, mtimeMs: l.at.mtimeMs })),
    compress: (file) => {                           // a gzip member added to the .gz when there is one: gunzip reads both
      const zipped = gzipSync(readFileSync(join(archive, file)))
      appendFileSync(join(archive, file + '.gz'), zipped)
      rmSync(join(archive, file))
    },
    move: (name, to) => {
      mkdirSync(archive, { recursive: true })
      if (existsSync(join(archive, to))) {          // that day has a file: this text goes after it
        appendFileSync(join(archive, to), readFileSync(join(f.s, name)))
        rmSync(join(f.s, name))
      } else renameSync(join(f.s, name), join(archive, to))
      appendFileSync(join(f.s, name), '')           // the log is there again at once, for a reader that opens it
    },
    drop: (file) => rmSync(join(archive, file), { force: true }),
    sessions: () => walk(sessions),
    dropSession: (path) => rmSync(path, { force: true }),
    tidy: () => tidyIn(sessions),
    chromes: () => {
      let n = 0
      for (const mock of names(join(f.t, 'mockups'))) {
        const chrome = join(f.t, 'mockups', mock, '.chrome')
        if (!existsSync(chrome)) continue
        rmSync(chrome, { recursive: true, force: true })
        n++
      }
      return n
    },
    say: (line) => appendFileSync(f.log, `${ymdhm(now())} ${line}\n`),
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
