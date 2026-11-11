// The runner's world as its parts in TypeScript see it, read and written for real: its folders, its files, its
// queue.log line, git and queue-add. The tests job's own world: testsworld.mjs; the waits': waitsworld.mjs; a
// Claude session's: sessionworld.mjs; the errors loop's: errorsworld.mjs; the shipping's: shipworld.mjs; the build
// loop's: buildworld.mjs; the tools runner's: toolsworld.mjs. The groom's and the docs sweep's are Rust's
// (board-window/src/cmds/groomrun.rs, docsweep/sweep.rs).
import { spawnSync } from 'node:child_process'
import { appendFileSync, closeSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync, realpathSync,
  renameSync, statSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { fileStamp, ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { laneBy, RUNNERS as LANE_RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'
import { testsJobFile } from '../../devboard/hooks/statefiles.ts'
import { DARK_FILE, darkIn, darkNow, darkOf } from './darkwake.ts'
import { REFACTOR2, REFACTOR2_TAG } from './builders.ts'
import { RUNNERS } from './hold.ts'
import { filesIn, onceTo } from './item.mjs'
import { pastLines } from './logrotateworld.mjs'
import { readOf } from './prw.ts'
import { testsJobNext } from './testsjob.ts'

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

const writeWhole = (path, data) => {                 // never half a file: the board may read it any moment
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path + '.tmp', JSON.stringify(data, null, 1))
  renameSync(path + '.tmp', path)
}

// tests-job.json after <step> of the tests job (runner/ts/testsjob.ts)
export const testsState = (file, step, tag, detail) =>
  writeWhole(file, testsJobNext(testsJobFile(readJson(file)), step, tag, detail, new Date()))

// tests-job.json with the SonarQube line (runner/ts/sonar.ts) set; the rest as it is
export const sonarState = (file, text) => writeWhole(file, { ...testsJobFile(readJson(file)), sonar: text })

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

// The folders of a part that is no runner (the watchdog and its doctors, the tests job, the errors loop): no runner's
// own Pause holds it, the top line's still does
export const noRunner = (f) => ({ ...f, pauses: '' })

// Linux has no CLOCK_UPTIME_RAW: its CLOCK_BOOTTIME counts sleep and CLOCK_MONOTONIC does not (the Mac's two, the other way)
const SLEPT = 'import time; c = time.clock_gettime; ' +
  'print(int(c(time.CLOCK_BOOTTIME) - c(time.CLOCK_MONOTONIC)) if hasattr(time, "CLOCK_BOOTTIME") ' +
  'else int(c(time.CLOCK_MONOTONIC) - c(time.CLOCK_UPTIME_RAW)))'

// Seconds this Mac's (or Linux's) clocks slept since it started: Python's clock that counts sleep minus the one that does not
// (node's own clocks all count it: its hrtime is the Mac's continuous clock); null when Python failed. Both count dark
// wake as awake. The watchdog reads it
export const clocksSlept = () => {
  const ran = spawnSync('/usr/bin/python3', ['-c', SLEPT], { encoding: 'utf8' })
  const slept = Number(ran.stdout)
  return ran.status === 0 && ran.stdout.trim() && Number.isFinite(slept) ? Math.max(0, slept) : null
}

// Seconds this Mac has slept since it started: the clocks' sleep plus the dark wake the watchdog noted in <state>
// (darkwake.ts); null when Python failed. The tests job reads it
export const macSlept = (state) => {
  const slept = clocksSlept()
  return slept === null ? null : slept + darkNow(darkOf(readText(join(state, DARK_FILE))), slept)
}

// The Mac in dark wake now (`pmset -g systemstate` with no Graphics: the lid closed, no screen, slow); false when pmset
// failed
export const darkWake = () =>
  darkIn(spawnSync('/usr/bin/pmset', ['-g', 'systemstate'], { encoding: 'utf8' }).stdout ?? '')

const runPython = (args, err) => {
  const ran = spawnSync('/usr/bin/python3', args, { encoding: 'utf8', stdio: ['inherit', 'pipe', err] })
  return { ok: ran.status === 0, out: chop(ran.stdout ?? '', '\n') }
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

const CLI = fileURLToPath(new URL('./cli.mjs', import.meta.url))
const runTool = (name, args, err) => {
  const ran = spawnSync(process.execPath, ['--no-warnings', CLI, name, ...args],
    { encoding: 'utf8', stdio: ['inherit', 'pipe', err], maxBuffer: 64 * 1024 * 1024,
      env: { ...process.env, QUEUE_BY: process.env.QUEUE_BY || 'the runner' } })   // queue.log says who moved an item
  return { ok: ran.status === 0, out: chop(ran.stdout ?? '', '\n') }
}

// One of the dev side's tools run (runner/ts/tools/<name>.mjs, as run-queue.sh <name> runs it), in a node of its own:
// its exit status and what it printed; its errors go to the tmux pane, as python()'s
export const tool = (name, ...args) => runTool(name, args, 1)

// The same tool run, its errors in queue.log
export const toolLogged = (log, name, ...args) => intoLog(log, (fd) => runTool(name, args, fd))

// target-sweep in a build folder: stamp before a whole cargo run; used after it deletes what that run did not use
export const targetSweep = (log, verb, folder) => toolLogged(log, 'target-sweep', verb, folder)
// test-sweep at a run's end in a build folder: what its dead test processes left in the temp folder goes
export const testSweep = (log, folder) => toolLogged(log, 'test-sweep', folder)

// <cmd> <args>, both what it prints and its errors into <log>, written afresh: what spawnSync said (its error: it did
// not start)
export function runInto(log, cmd, args, how, flag = 'w') {
  mkdirSync(dirname(log), { recursive: true })
  const fd = openSync(log, flag)
  try {
    return spawnSync(cmd, args, { ...how, stdio: ['ignore', fd, fd] })
  } finally {
    closeSync(fd)
  }
}

// The old Python app's tests went with it ("The Python goes", 2026-11-06): a run of them is a pass with no test, in the
// words the readers know
export function noPythonTests(log) {
  writeFileSync(log, 'tests/run.sh is gone with the old Python app: no Python test runs.\nRan 0 tests in 0.0s\n\nOK\nALL CHECKS PASSED (Ran 0 tests in 0.0s OK)\n')
  return { status: 0 }
}

// PR Watch's tests/run.sh <tests> in <folder>, what it prints into <log> (written afresh), with <extra> in its
// environment: what spawnSync said; one that did not start says why in the log
export function runTests(log, folder, tests, extra = {}) {
  if (!existsSync(join(folder, 'tests', 'run.sh'))) return noPythonTests(log)
  const ran = runInto(log, 'tests/run.sh', tests, { cwd: folder, env: ownEnv(extra) })
  if (ran.error) appendFileSync(log, `tests/run.sh: ${ran.error.message}\n`)
  return ran
}

const SSH_NOISE = /post-quantum|store now|upgraded/   // the SSH warnings git passes on

const GIT = { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 }

// git -C <folder> <args>: what it printed, kept (a file's whole text too)
export const git = (folder, ...args) => spawnSync('git', ['-C', folder, ...args], GIT)

// The same git, killed after <seconds>: an error saying so (the parse check's reads: a check that never stalls)
export const gitWithin = (seconds, folder, ...args) => {
  const ran = spawnSync('git', ['-C', folder, ...args], { ...GIT, timeout: seconds * 1000, killSignal: 'SIGKILL' })
  if (ran.error?.code === 'ETIMEDOUT') throw new Error(`git ${args.join(' ')} timed out after ${seconds} s`)
  return ran
}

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

const queued = (f, lane) => filesIn(join(f.t, 'queue'), join(f.t, 'queue', lane), onceTo(f.log)).map((i) => i.text)   // a queue folder's items, pairs too

const items = (folder) => {                          // the inbox's item files, in name order
  try {
    return readdirSync(folder).filter((n) => n.endsWith('.item')).sort().map((n) => readText(join(folder, n)))
  } catch {
    return []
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

// What every runner build runs with: no incremental files, as CI builds do (a large share of each target/; target-sweep)
export const BUILD_ENV = { CARGO_INCREMENTAL: '0' }

// A command's environment: the runner's own, without what the runner takes from it (a command run under the tools
// runner, check.sh's tests, is no tools runner; tests/run.sh gets no runner folder), with <extra>
export const ownEnv = (extra) => {
  const env = { ...process.env, ...BUILD_ENV, ...extra }
  for (const k of TAKEN) delete env[k]
  return env
}

// A queue.log line: in queue.log and on the tmux pane
export const sayer = (f) => (line) => {
  const text = `${ymdhm(new Date())} ${f.tag}${line}`
  appendFileSync(f.log, text + '\n')
  console.log(text)
}

// The World of runner/ts/bugitems.ts (the tests job's items: they go to the tests runner's queue)
export function bugWorld(f) {
  const flakyLog = join(f.s, 'flaky.log')
  return {
    now: () => new Date(),
    // what is queued: the queue folders' items and the inbox, the bug runner's and the tests runner's
    queue: () => [...items(join(f.t, 'inbox')), ...items(join(f.t, 'inbox', 'bugs')), ...items(join(f.t, 'inbox', 'tests')),
      ...queued(f, 'app'), ...queued(f, 'bugs'), ...queued(f, 'tests')].join('\n'),
    // the item file in sessions/, then queue-add on it, in the tests queue; <timeout>: ms it may take (none: no limit);
    // <force>: for a fix with no choice in it (queue-add's --force)
    add: (item, lane = 'tests', timeout, force = false) => {
      const file = join(f.t, 'sessions', item.name + '.item')
      mkdirSync(dirname(file), { recursive: true })
      writeFileSync(file, item.text)
      const args = ['queue-add', item.name, file, '--lane', lane, ...(force ? ['--force'] : [])]
      const ran = spawnSync(join(f.t, 'run-queue.sh'), args,
        { encoding: 'utf8', timeout, env: { ...process.env, QUEUE_NO_FOLD: '1' } })   // a runner's add asks no fold question
      const said = firstLine(ran.stdout ?? '') || firstLine(ran.stderr ?? '') || String(ran.error ?? '')
      return { ok: ran.status === 0, said }
    },
    say: sayer(f),
    testsJob: (step, tag, test) => testsState(join(f.s, 'tests-job.json'), step, tag, test),
    flakyLog: () => pastLines(flakyLog).join('\n'),     // the kept days: a test's flaky days are counted across them
    flaky: (line) => appendFileSync(flakyLog, line),
  }
}

// A suite log's lines; no log: an error, which cli.mjs says in queue.log
export const logLines = (path) => splitLines(readFileSync(path, 'utf8'))
