// The runner's world as its parts in TypeScript see it, read and written for real: its folders, its files, its
// queue.log line and git. The waits' world: waitsworld.mjs; a Claude session's: sessionworld.mjs; the errors loop's:
// errorsworld.mjs; the shipping's: shipworld.mjs. The runners' loops', the groom's, the docs sweep's and the tests job's
// are Rust's (board-window/src/loops/, cmds/groomrun.rs, docsweep/sweep.rs, testsjob/).
import { spawnSync } from 'node:child_process'
import { appendFileSync, closeSync, existsSync, openSync, readFileSync, realpathSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { fileStamp, ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { laneBy, RUNNERS as LANE_RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { darkIn } from './darkwake.ts'
import { REFACTOR2, REFACTOR2_TAG } from './builders.ts'
import { RUNNERS } from './hold.ts'
import { readOf } from './prw.ts'

const BIN_DIRS = ['/opt/homebrew/bin', '/usr/local/bin', '/usr/bin', '/bin', join(homedir(), '.local', 'bin')]    // fixed folders, never the PATH
export const PRW = existsSync(join(homedir(), '.local', 'bin', 'prw')) ? join(homedir(), '.local', 'bin', 'prw') : 'prw'   // the runner's tmux may lack ~/.local/bin on its PATH

// PR Watch's public command: `prw <words>` read as JSON (prw.ts readOf), <limitSeconds> to answer; { json } or { failed }
export function prwJson(words, limitSeconds, prw = PRW) {
  const ran = spawnSync(prw, words, { encoding: 'utf8', timeout: limitSeconds * 1000, maxBuffer: 64 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'pipe'] })
  return readOf(words, ran)
}
export const chop = (s, ch) => { let e = s.length; while (e > 0 && s[e - 1] === ch) e--; return s.slice(0, e) }    // <s> without <ch> at its end
export const bin = (name) => BIN_DIRS.map((d) => join(d, name)).find((p) => existsSync(p)) ?? name    // a program's full path

export const readJson = (path) => {                         // none or bad JSON: undefined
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

// A time in a file's name: 20261007-143005, this Mac's time
export { fileStamp }

// That process runs, as bash's kill -0
export const alive = (pid) => {
  try {
    return process.kill(Number(pid), 0)
  } catch {
    return false
  }
}

export const firstLine = (text) => text.split('\n').find((l) => l.trim()) ?? ''

// The folders of a part that is no runner (the watchdog and its doctors, the errors loop): no runner's
// own Pause holds it, the top line's still does
export const noRunner = (f) => ({ ...f, pauses: '' })

// Linux has no CLOCK_UPTIME_RAW: its CLOCK_BOOTTIME counts sleep and CLOCK_MONOTONIC does not (the Mac's two, the other way)
const SLEPT = 'import time; c = time.clock_gettime; ' +
  'print(int(c(time.CLOCK_BOOTTIME) - c(time.CLOCK_MONOTONIC)) if hasattr(time, "CLOCK_BOOTTIME") ' +
  'else int(c(time.CLOCK_MONOTONIC) - c(time.CLOCK_UPTIME_RAW)))'

// Seconds this Mac's (or Linux's) clocks slept since it started: Python's clock that counts sleep minus the one that does not
// (node's own clocks all count it: its hrtime is the Mac's continuous clock); null when Python failed. Both count dark
// wake as awake. The watchdog reads it; the tests job's reading is Rust's (board-window/src/testsjob/yielding.rs)
export const clocksSlept = () => {
  const ran = spawnSync('/usr/bin/python3', ['-c', SLEPT], { encoding: 'utf8' })
  const slept = Number(ran.stdout)
  return ran.status === 0 && ran.stdout.trim() && Number.isFinite(slept) ? Math.max(0, slept) : null
}

// The Mac in dark wake now (`pmset -g systemstate` with no Graphics: the lid closed, no screen, slow); false when pmset
// failed
export const darkWake = () =>
  darkIn(spawnSync('/usr/bin/pmset', ['-g', 'systemstate'], { encoding: 'utf8' }).stdout ?? '')

// run(<log's file descriptor>), the log open for adding: a command's errors in queue.log, as bash's 2>>"$LOG"
function intoLog(log, run) {
  const fd = openSync(log, 'a')
  try {
    return run(fd)
  } finally {
    closeSync(fd)
  }
}

const CLI = fileURLToPath(new URL('./cli.mjs', import.meta.url))
const runTool = (name, args, err) => {
  const ran = spawnSync(process.execPath, ['--no-warnings', CLI, name, ...args],
    { encoding: 'utf8', stdio: ['inherit', 'pipe', err], maxBuffer: 64 * 1024 * 1024,
      env: { ...process.env, QUEUE_BY: process.env.QUEUE_BY || 'the runner' } })   // queue.log says who moved an item
  return { ok: ran.status === 0, out: chop(ran.stdout ?? '', '\n') }
}

// One of the dev side's tools run (runner/ts/tools/<name>.mjs, as run-queue.sh <name> runs it), in a node of its own:
// its exit status and what it printed; its errors go to the tmux pane, as from bash
// (node's own stderr is ts's to read)
export const tool = (name, ...args) => runTool(name, args, 1)

// The same tool run, its errors in queue.log
export const toolLogged = (log, name, ...args) => intoLog(log, (fd) => runTool(name, args, fd))

const SSH_NOISE = /post-quantum|store now|upgraded/   // the SSH warnings git passes on

const GIT = { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 }

// git -C <folder> <args>: what it printed, kept (a file's whole text too)
export const git = (folder, ...args) => spawnSync('git', ['-C', folder, ...args], GIT)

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

export const isDir = (path) => {                     // as bash's [ -d <path> ]
  try {
    return statSync(path).isDirectory()
  } catch {
    return false
  }
}

export const ageOf = (path) => {                     // seconds since <path> was last written; none: null
  try {
    return (Date.now() - statSync(path).mtimeMs) / 1000
  } catch {
    return null
  }
}

// What each lane (LANE=, its env name in lanetable.ts, which holds the rest of its names) has of its own: its build and fix
// folders, the lane whose file keeps the last sha it shipped (marks: lanestate.mjs; the tools runner shares the feature
// runner's), and its stop (its lane id: a loop ends after its item). Its Pause's name and its queue.log tag come from the table.
const OWN = {
  '': { dev: 'dev', fix: 'fix', marks: '' },
  bugs: { dev: 'bugs', fix: 'bugfix', marks: 'bugs' },
  testfix: { dev: 'testfix', fix: 'testfix-fix', marks: 'testfix' },
  tools: { dev: 'dev', fix: 'fix', marks: '' },
  refactor: { dev: 'refactor', fix: 'refactor-fix', marks: 'refactor' },
}
const LANES = Object.fromEntries(LANE_RUNNERS.map((r) => [r.env, { ...OWN[r.env], pauses: r.state, tag: r.tag, stop: r.id }]))

// The runner's folders (they were run-queue.sh's first lines): the tools root T (this file's ../..: the clone's dev/),
// its state/ and queue.log, the clone (T's parent, or PR_WATCH_REPO), its work folders (work(name): <w>/<name>, w the
// folder pr-watch-work beside the clone unless PR_WATCH_WORK names another; the maintainer, 2026-10-13: "I want to be
// able to continue development from any github host or machine", then "yes group them"), and what the lane has of its
// own (LANES above; '' for a part no runner's Pause holds: pauses) and who it is in a lock it holds (hold.ts; WHO: a
// doctor's push says so); HELD: the lock its caller holds; PR_WATCH_TOOLS: another tools root, a test's own
const T = fileURLToPath(new URL('../..', import.meta.url)).replace(/\/$/, '')
export function folders(env = process.env) {
  const t = env.PR_WATCH_TOOLS || T
  const s = join(t, 'state')
  const repo = env.PR_WATCH_REPO || dirname(t)
  const w0 = env.PR_WATCH_WORK || join(dirname(repo), 'pr-watch-work')   // the work folders, together beside the clone
  const w = existsSync(w0) ? realpathSync(w0) : w0   // setup.sh's link to pr-watch-work.noindex: the real folder, always
  const work = (name) => join(w, name)               // every work folder: dev, bugs, fix, bugfix, ship, tools ...
  const lane = env.LANE ?? ''
  const second = lane === 'refactor' && env.BUILDER === '2'   // the Refactor lane's second builder: its own folders and tag; its stop and pauses are the lane's
  const own = second ? { ...LANES.refactor, dev: 'refactor-2', fix: 'refactor-2-fix', marks: 'refactor2', tag: REFACTOR2_TAG } : LANES[lane] ?? LANES['']
  return { builder: env.BUILDER || '1', t, s, log: join(s, 'queue.log'), w, work, repo, test: work('test'),
    dev: work(own.dev), fix: work(own.fix), marks: own.marks, stop: own.stop, tag: own.tag, lane, tmux: second ? REFACTOR2 : laneBy('env', lane)?.tmux ?? '',
    held: env.HELD ?? '', pauses: own.pauses, who: env.WHO || RUNNERS[lane] || RUNNERS[''] }
}

// PR Watch's own state folder, as the installed app's settings name it (state_dir; none named: the app's own), where
// it keeps the edits other sessions made to its skills (runner/prompt.md, step 0)
export const appConfig = (home = process.env.HOME ?? '') =>
  readJson(join(home, 'Library', 'Application Support', 'PR Watch', 'config.json'))
export function appStateDir(home = process.env.HOME ?? '') {
  const app = join(home, 'Library', 'Application Support', 'PR Watch')
  const named = appConfig(home)?.state_dir
  return typeof named === 'string' && named ? named.replace(/^~(?=\/|$)/, home) : join(app, 'state')
}

// A build prompt as its session reads it: {TOOLS} the tools root, {STATE_DIR} PR Watch's state folder, and each
// ../pr-watch-work/ the work folders beside the clone, or their full path when PR_WATCH_WORK names another place
export const fillPrompt = (text, f, stateDir = appStateDir()) => text.replaceAll('{TOOLS}', f.t)
  .replaceAll('{STATE_DIR}', stateDir)
  .replaceAll('../pr-watch-work/', f.w === join(dirname(f.repo), 'pr-watch-work') ? '../pr-watch-work/' : f.w + '/')

// What the runner takes from its environment (its lane, the lock its caller holds, who it is in a lock, a built commit
// to ship first), the folders its bash once handed its parts (a runner started before step 8 still has them), and the
// clone and build folders a test names (a check the runner runs finds its own)
export const TAKEN = ['LANE', 'BUILDER', 'HELD', 'WHO', 'FIRST', 'T', 'S', 'LOG', 'TAG', 'DEV', 'REPO', 'TEST', 'W', 'FIX', 'SHIPPED',
  'PR_WATCH_REPO', 'PR_WATCH_WORK', 'PR_WATCH_TOOLS']

// A queue.log line: in queue.log and on the tmux pane
export const sayer = (f) => (line) => {
  const text = `${ymdhm(new Date())} ${f.tag}${line}`
  appendFileSync(f.log, text + '\n')
  console.log(text)
}
