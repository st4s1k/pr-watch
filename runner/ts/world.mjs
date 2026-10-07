// The runner's world as its parts in TypeScript see it, read and written for real: its files, its queue.log line, git
// and queue-add.py. Its folders come from run-queue.sh, as ts passes them (runner/ts.sh): T, S, LOG, TAG, DEV, REPO,
// TEST, and for the shipping W, FIX, SHIPPED. The tests job's own world: testsworld.mjs; the waits': waitsworld.mjs; a
// Claude session's: sessionworld.mjs; the errors loop's: errorsworld.mjs; the groom session's: groomworld.mjs; the
// shipping's: shipworld.mjs; the build loop's: buildworld.mjs; the tools runner's: toolsworld.mjs.
import { spawnSync } from 'node:child_process'
import { appendFileSync, closeSync, mkdirSync, openSync, readdirSync, readFileSync, renameSync, statSync,
  writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { testsJobFile } from '../../devboard/hooks/statefiles.ts'
import { testsJobNext } from './testsjob.ts'

const readJson = (path) => {                         // none or bad JSON: undefined
  try {
    return JSON.parse(readFileSync(path, 'utf8'))
  } catch {
    return undefined
  }
}

export const readText = (path) => {                  // none: ''
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}

const writeWhole = (path, data) => {                 // never half a file: the board may read it any moment
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path + '.tmp', JSON.stringify(data, null, 1))
  renameSync(path + '.tmp', path)
}

// tests-job.json after <step> of the tests job (runner/ts/testsjob.ts)
export const testsState = (file, step, tag, detail) =>
  writeWhole(file, testsJobNext(testsJobFile(readJson(file)), step, tag, detail, new Date()))

export const firstLine = (text) => text.split('\n').find((l) => l.trim()) ?? ''

const runPython = (args, err) => {
  const ran = spawnSync('/usr/bin/python3', args, { encoding: 'utf8', stdio: ['inherit', 'pipe', err] })
  return { ok: ran.status === 0, out: (ran.stdout ?? '').replace(/\n+$/, '') }
}

// A Python part of the runner run: its exit status and what it printed; its errors go to the tmux pane, as from bash
// (node's own stderr is ts's to read)
export const python = (...args) => runPython(args, 1)

// run(<log's file descriptor>), the log open for adding: a command's errors in queue.log, as bash's 2>>"$LOG"
export function intoLog(log, run) {
  const fd = openSync(log, 'a')
  try {
    return run(fd)
  } finally {
    closeSync(fd)
  }
}

// The same Python run, its errors in queue.log
export const pythonLogged = (log, ...args) => intoLog(log, (fd) => runPython(args, fd))

// <cmd> <args>, both what it prints and its errors into <log>, written afresh: what spawnSync said (its error: it did
// not start)
export function runInto(log, cmd, args, how) {
  mkdirSync(dirname(log), { recursive: true })
  const fd = openSync(log, 'w')
  try {
    return spawnSync(cmd, args, { ...how, stdio: ['ignore', fd, fd] })
  } finally {
    closeSync(fd)
  }
}

const SSH_NOISE = /post-quantum|store now|upgraded/   // the SSH warnings git passes on

// git -C <folder> <args>: what it printed, kept (a file's whole text too)
export const git = (folder, ...args) =>
  spawnSync('git', ['-C', folder, ...args], { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 })

// The same git, what it says on the tmux pane without the SSH warnings (it was common.sh's quiet_git); true when it
// went well
export const quietGit = (folder, ...args) => {
  const ran = git(folder, ...args)
  const said = ((ran.stdout ?? '') + (ran.stderr ?? '')).split('\n').filter((l) => l && !SSH_NOISE.test(l))
  if (said.length) console.log(said.join('\n'))
  return ran.status === 0
}

// A child process's exit status, once it ended; 127 when it never started
export const exited = (child) => new Promise((done) => {
  child.once('close', (code) => done(code ?? 1))
  child.once('error', () => done(127))
})

// The same git: true when it went well; what it printed, trimmed
export const gitOk = (folder, ...args) => git(folder, ...args).status === 0
export const gitOut = (folder, ...args) => (git(folder, ...args).stdout ?? '').trim()

const gitShow = (folder, what) => git(folder, 'show', what).stdout ?? ''

export const isDir = (path) => {                     // as bash's [ -d <path> ]
  try {
    return statSync(path).isDirectory()
  } catch {
    return false
  }
}

const items = (folder) => {                          // the inbox's item files, in name order
  try {
    return readdirSync(folder).filter((n) => n.endsWith('.item')).sort().map((n) => readText(join(folder, n)))
  } catch {
    return []
  }
}

// The runner's folders, from the environment, with its lane, its STOP file (STOP: a loop ends after its item) and the
// lock its caller holds (HELD); one of <needed> missing: the part was not called through ts. The tools runner has no
// DEV or TEST: its parts need T, S, LOG. The shipping's own: W (~/Workspace), FIX (the fix folder) and SHIPPED (the
// file of the last sha shipped)
export const FOLDERS = ['T', 'S', 'LOG', 'TAG', 'DEV', 'REPO', 'TEST']
export const HANDED = [...FOLDERS, 'W', 'FIX', 'SHIPPED', 'LANE', 'STOP', 'HELD']   // what ts hands a part
export function folders(env = process.env, needed = FOLDERS) {
  const missing = needed.filter((k) => k !== 'TAG' && !env[k])
  if (missing.length) throw new Error(`no ${missing.join(', ')}: run it through run-queue.sh (ts, runner/ts.sh)`)
  return { t: env.T, s: env.S, log: env.LOG, tag: env.TAG ?? '', dev: env.DEV, repo: env.REPO, test: env.TEST,
    w: env.W, fix: env.FIX, shipped: env.SHIPPED, lane: env.LANE ?? '', stop: env.STOP ?? '', held: env.HELD ?? '' }
}

// A command's environment: the runner's own, without what ts handed to node (bash never passed it on), with <extra>
export const ownEnv = (extra) => {
  const env = { ...process.env, ...extra }
  for (const k of HANDED) delete env[k]
  return env
}

// A queue.log line, as common.sh's say: in queue.log and on the tmux pane
export const sayer = (f) => (line) => {
  const text = `${ymdhm(new Date())} ${f.tag}${line}`
  appendFileSync(f.log, text + '\n')
  console.log(text)
}

// The World of runner/ts/bugitems.ts
export function bugWorld(f) {
  const flakyLog = join(f.s, 'flaky.log')
  return {
    now: () => new Date(),
    queue: () => [gitShow(f.dev, 'HEAD:WORK.md'), gitShow(f.repo, 'origin/main:WORK.md'), ...items(join(f.t, 'inbox')),
      ...items(join(f.t, 'inbox', 'bugs'))].join('\n'),
    add: (item) => {                                 // the item file in sessions/, then queue-add.py on it
      const file = join(f.t, 'sessions', item.name + '.item')
      mkdirSync(dirname(file), { recursive: true })
      writeFileSync(file, item.text)
      const ran = spawnSync(join(f.t, 'runner', 'queue-add.py'), [item.name, file], { encoding: 'utf8' })
      const said = firstLine(ran.stdout ?? '') || firstLine(ran.stderr ?? '') || String(ran.error ?? '')
      return { ok: ran.status === 0, said }
    },
    say: sayer(f),
    testsJob: (step, tag, test) => testsState(join(f.s, 'tests-job.json'), step, tag, test),
    flakyLog: () => readText(flakyLog),
    flaky: (line) => appendFileSync(flakyLog, line),
  }
}

// A suite log's lines; no log: an error, which ts says in queue.log
export const logLines = (path) => splitLines(readFileSync(path, 'utf8'))
