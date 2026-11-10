// run-queue.sh errorwatch --take|--outcome|--back|--settle|--lines|--ack|--untake|--list|--clear|--clear-done|--clear-shown ...:
// the installed PR Watch's error records for the runner's errors loop (runner/ts/errorsworld.mjs, the triage session)
// and the dev board's Errors card (runner/ts/errorwatch.ts says each call). Its world, read and written for real: PR
// Watch's public command (prw), the runners' own red errors from the board's read (the Rust program,
// runner/ts/boardread.mjs, and runner/ts/runnererrors.ts), state/.errors-told.json (what was told, when the last batch went),
// state/errors.json (errorstore.ts), state/errors-read.json, state/health.json, queue-add for an
// item that came back, queue.log. One call at a time: under a lock beside .errors-told.json
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { boardRead } from '../boardread.mjs'
import { entriesOf, kept } from '../errorstore.ts'
import { errorwatch } from '../errorwatch.ts'
import { pastLines } from '../logrotateworld.mjs'
import { runnerErrors } from '../runnererrors.ts'
import { pyJson } from '../pyform.ts'
import { load, save, withLock } from '../records.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '--take|--outcome|--back|--settle|--lines|--ack|--untake|--list|--clear|--clear-done|--clear-shown ...',
  help: "the installed PR Watch's error records, for the errors loop and the board's Errors card. One call at a time, under a lock.\n" +
    'A wrong call says each option.',
}

const PRW = join(homedir(), '.local', 'bin', 'prw')   // the runner's tmux may lack ~/.local/bin on its PATH
const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

// The runners' own red errors on the board now; null when the board's read fails
export function boardErrors(t = folders().t) {
  const { data } = boardRead(t)
  return data ? runnerErrors(data, new Date()) : null
}

// PR Watch's public command, prw: (exit code, output); (2, '') when it cannot run (not installed, too slow)
export function ctl(args) {
  const ran = spawnSync(existsSync(PRW) ? PRW : 'prw', args, { encoding: 'utf8', timeout: 60000, maxBuffer: 64 * 1024 * 1024 })
  return ran.error || ran.status === null ? { code: 2, out: '' } : { code: ran.status, out: ran.stdout ?? '' }
}

// queue-add --force <name> <item>: its exit status, and what it said (both streams)
export function queueAdd(name, item) {
  const ran = spawnSync(process.execPath, ['--no-warnings', CLI, 'queue-add', '--force', name, item],
    { encoding: 'utf8', env: { ...process.env, QUEUE_NO_FOLD: '1' } })   // a runner's add asks no fold question
  return { code: ran.status ?? 1, said: ((ran.stdout ?? '') + (ran.stderr ?? '')).trim() }
}

const json = (path) => {                            // none or no JSON: undefined
  try {
    return JSON.parse(readFileSync(path, 'utf8'))
  } catch {
    return undefined
  }
}

// The ErrorWatchWorld of runner/ts/errorwatch.ts: <state> the tools' state/, <log> queue.log;
// <more> the parts a test makes up (ctl, queueAdd, runnerErrors, now, print, fail)
export function errorWatchWorld({ state, log }, more = {}) {
  const told = join(state, '.errors-told.json')
  const store = join(state, 'errors.json')
  return {
    now: new Date(),
    ctl,
    runnerErrors: boardErrors,
    told: () => {
      const t = json(told)
      return t && typeof t === 'object' && !Array.isArray(t) && Object.keys(t).length
        ? { ...t, told: t.told && typeof t.told === 'object' ? t.told : {} } : null
    },
    saveTold: (t) => {                              // as Python's json.dump: ", " and ": "
      mkdirSync(state, { recursive: true })
      writeFileSync(told + '.tmp', pyJson(t))
      renameSync(told + '.tmp', told)
    },
    store: () => entriesOf(load(store, [])),
    saveStore: (entries) => {
      mkdirSync(dirname(store), { recursive: true })
      save(store, kept(entries))
    },
    health: () => json(join(state, 'health.json')),
    readFailed: (why) => {                          // none while it reads; else the reason, for the board
      const path = join(state, 'errors-read.json')
      if (why === null) rmSync(path, { force: true })
      else {
        mkdirSync(state, { recursive: true })
        writeFileSync(path, JSON.stringify({ why, at: new Date().toISOString() }))
      }
    },
    read: (path) => readFileSync(path, 'utf8'),
    write: (path, text) => writeFileSync(path, text),
    queueAdd,
    log: () => pastLines(log),
    print: (line) => console.log(line),
    fail: (line) => console.error(line),
    ...more,
  }
}

export async function main(args) {
  const f = folders()
  let failed = false
  const w = errorWatchWorld({ state: f.s, log: f.log }, {
    fail: (line) => {
      console.error(line)
      failed = true
    },
  })
  withLock(join(f.s, '.errors-told.json.lock.d'), () => errorwatch(w, args))
  return failed ? 1 : 0
}
