// What the dev side's tools share for their own files, read and written for real: a JSON record read and saved in one
// step (never half written), a record changed or an entry added to it under a lock (two at once both kept), and a new
// file under a name not taken yet. The lane files, the builders' claims, the errors watch and the queue folder use it; a short
// name from a title is records.ts's slug. Its Rust twin, for the groom's and the docs sweep's records: board-window/src/cmds/files.rs.
import { closeSync, mkdirSync, openSync, readFileSync, renameSync, rmSync, statSync, writeFileSync, writeSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'

const STALE_MS = 120_000                             // a lock no one let go of in 2 min: its holder died
const nap = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms)

// The JSON record at <path>; a copy of <empty> when it is not there or not JSON
export function load(path, empty) {
  try {
    return JSON.parse(readFileSync(path, 'utf8'))
  } catch {
    return structuredClone(empty)
  }
}

// <record> written to <path> in one step: a reader never sees half of it (Python's json.dump with indent=1)
export function save(path, record) {
  const tmp = join(dirname(path), `.${basename(path)}.${process.pid}.${Date.now()}.tmp`)
  writeFileSync(tmp, JSON.stringify(record, null, 1))
  renameSync(tmp, path)
}

const alive = (pid) => {
  try {
    return process.kill(pid, 0)
  } catch (error) {
    return error.code === 'EPERM'
  }
}

// The lock's holder has gone: its pid (the file pid in it) no longer runs, or, with no pid written, it is older than
// 2 min (a holder that died between the mkdir and the write)
function dead(lock) {
  let pid = Number.NaN
  try {
    pid = Number(readFileSync(join(lock, 'pid'), 'utf8'))
  } catch { /* none written yet */ }
  if (Number.isInteger(pid) && pid > 0) return !alive(pid)
  return Date.now() - statSync(lock).mtimeMs > STALE_MS
}

// <fn>() run while this process alone holds the lock <lock> (a folder made with mkdir: one maker wins, its pid in it,
// as the flock it replaces held until its process ended); a lock whose holder has gone is taken over. Its value
export function withLock(lock, fn) {
  mkdirSync(dirname(lock), { recursive: true })
  for (;;) {
    try {
      mkdirSync(lock)
      writeFileSync(join(lock, 'pid'), String(process.pid))
      break
    } catch (error) {
      if (error.code !== 'EEXIST') throw error
      try {
        if (dead(lock)) rmSync(lock, { recursive: true, force: true })
      } catch { /* gone meanwhile: try again */ }
      nap(50)
    }
  }
  try {
    return fn()
  } finally {
    rmSync(lock, { recursive: true, force: true })
  }
}

// The record changed by <change>(record), which edits it in place, and saved. Under a lock: two at once keep both
export function update(path, empty, change) {
  withLock(path + '.lock.d', () => {
    const record = load(path, empty)
    change(record)
    save(path, record)
  })
}

// <entry> added at the end of the record's <kind> list. Under a lock: a session that notes two things at once keeps both
export const append = (path, empty, kind, entry) => update(path, empty, (record) => {
  (record[kind] ??= []).push(entry)
})

// <text> in <folder>/<stem><ext>, or <stem>-2<ext>, -3 … when that name is taken: never over a file already there.
// Its path
export function writeNew(folder, stem, ext, text) {
  mkdirSync(folder, { recursive: true })
  for (let n = 1; ; n++) {
    const path = join(folder, `${stem}${n === 1 ? '' : `-${n}`}${ext}`)
    let fd
    try {
      fd = openSync(path, 'wx')
    } catch (error) {
      if (error.code === 'EEXIST') continue
      throw error
    }
    try {
      writeSync(fd, text)
    } finally {
      closeSync(fd)
    }
    return path
  }
}
