// run-queue.sh errorwatch --take|--outcome|--back|--settle|--lines|--ack|--untake|--list|--clear|--clear-done|--clear-shown ...:
// the installed PR Watch's error records for the runner's errors loop (runner/ts/errorsworld.mjs, the triage session)
// and the dev board's Errors card (runner/ts/errorwatch.ts says each call). Its world, read and written for real: PR
// Watch's public command (pr-watch-ctl.sh), the runners' own red errors from the board's read (progress.mjs --json
// --peek, runner/ts/runnererrors.ts), state/.errors-told.json (what was told, when the last batch went),
// state/errors.json (errorstore.ts), state/health.json, PR Watch's actions.log in its state_dir, queue-add for an
// item that came back, queue.log and the bug runner's inbox. One call at a time: under a lock beside .errors-told.json
import { spawnSync } from 'node:child_process'
import { mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { requeues } from '../../../devboard/hooks/reader/requeued.ts'
import { entriesOf, kept } from '../errorstore.ts'
import { errorwatch } from '../errorwatch.ts'
import { runnerErrors } from '../runnererrors.ts'
import { pyJson, splitlines } from '../pyform.ts'
import { load, save, withLock } from '../records.mjs'
import { appStateDir, folders, readText } from '../world.mjs'

const CTL = '/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/pr-watch-ctl.sh'
const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const PROGRESS = fileURLToPath(new URL('../../../devboard/progress.mjs', import.meta.url))

// The runners' own red errors on the board now; null when the board's read fails
export function boardErrors() {
  const ran = spawnSync(process.execPath, ['--no-warnings', PROGRESS, '--json', '--peek'],
    { encoding: 'utf8', timeout: 60000, maxBuffer: 64 * 1024 * 1024 })
  try {
    return ran.error || ran.status !== 0 ? null : runnerErrors(JSON.parse(ran.stdout), new Date())
  } catch {
    return null
  }
}

// PR Watch's public command: (exit code, output); (2, '') when it cannot run (not installed, too slow)
export function ctl(args) {
  const ran = spawnSync(CTL, args, { encoding: 'utf8', timeout: 60000, maxBuffer: 64 * 1024 * 1024 })
  return ran.error || ran.status === null ? { code: 2, out: '' } : { code: ran.status, out: ran.stdout ?? '' }
}

// queue-add --force <name> <item>: its exit status, and what it said (both streams)
export function queueAdd(name, item) {
  const ran = spawnSync(process.execPath, ['--no-warnings', CLI, 'queue-add', '--force', name, item], { encoding: 'utf8' })
  return { code: ran.status ?? 1, said: ((ran.stdout ?? '') + (ran.stderr ?? '')).trim() }
}

const json = (path) => {                            // none or no JSON: undefined
  try {
    return JSON.parse(readFileSync(path, 'utf8'))
  } catch {
    return undefined
  }
}

// The bug runner's inbox as the board's reader/requeued.ts reads it: its files and their text
const inboxIo = {
  read: async (path) => {
    try {
      return readFileSync(path, 'utf8')
    } catch {
      return null
    }
  },
  list: async (path) => {
    try {
      return readdirSync(path).map((name) => {
        const s = statSync(join(path, name))
        return { name, kind: s.isFile() ? 'file' : s.isDirectory() ? 'dir' : 'other', size: s.size, mtimeMs: s.mtimeMs }
      })
    } catch {
      return []
    }
  },
}

export const requeuedIn = (inbox) => requeues(inboxIo, inbox)

// The ErrorWatchWorld of runner/ts/errorwatch.ts: <state> the tools' state/, <log> queue.log, <home> whose PR Watch;
// <more> the parts a test makes up (ctl, queueAdd, runnerErrors, now, print, fail, requeued)
export function errorWatchWorld({ state, log, home }, more = {}) {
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
    actions: () => readText(join(appStateDir(home), 'actions.log')),
    read: (path) => readFileSync(path, 'utf8'),
    write: (path, text) => writeFileSync(path, text),
    queueAdd,
    log: () => splitlines(readText(log)),
    requeued: [],
    print: (line) => console.log(line),
    fail: (line) => console.error(line),
    ...more,
  }
}

export async function main(args) {
  const f = folders()
  const requeued = ['--list', '--clear', '--clear-done'].includes(args[0]) ? await requeuedIn(join(f.t, 'inbox', 'bugs')) : []
  let failed = false
  const w = errorWatchWorld({ state: f.s, log: f.log, home: process.env.HOME || homedir() }, {
    requeued,
    fail: (line) => {
      console.error(line)
      failed = true
    },
  })
  withLock(join(f.s, '.errors-told.json.lock.d'), () => errorwatch(w, args))
  return failed ? 1 : 0
}
