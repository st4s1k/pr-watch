// A temp HOME for the runner run for real, as the maintainer, the board and tmux run it (run-queue.sh,
// runner/tools-runner.sh, a part alone by cli.mjs): a copy of the tools (runner/, usage/, hooks/, the board's hooks/
// the runner's TypeScript shares, run-queue.sh) in ~/Workspace/pr-watch-tools, or a pr-watch clone's dev/ with its bare
// origin (clone()); fakes first on PATH: claude (a test's own node script, fakeClaude), tmux that starts nothing (the
// sessions it calls alive listed in ~/alive), pgrep that sees only the test's own processes; the usage gate a fake
// that is open unless GATE_RC, and presses GATE_STOP when set (the devboard program is the real one but for `gate-ask` and `usage`). Each command runs in a process group of its own, ended
// with the test (a loop it started goes no further), and the HOME is deleted then. Never the live folder, its state/
// or sessions/, never a real tmux or claude. It was devboard/tests/test_toolsrunner.py's Home.
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync }
  from 'node:fs'
import { constants, tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { isoSeconds } from '../../../devboard/hooks/reader/clock.ts'
import { TAKEN } from '../world.mjs'
import { program } from './boardkit.mjs'

export const TOOLS = fileURLToPath(new URL('../../..', import.meta.url)).replace(/\/$/, '')   // dev/
export const STAMP = String.raw`\d{4}-\d\d-\d\d \d\d:\d\d `   // a queue.log line's stamp
export const SAID = `(?:^|\\n)${STAMP}`                    // the same, at a line's start

const TMUX = `#!/bin/bash
echo "$*" >> "$TMUX_LOG"
[ "$1" = has-session ] && { grep -qxF "\${3#=}" "$TMUX_ALIVE" 2>/dev/null; exit $?; }   # "=name": that session by its exact name
exit 0
`
// the machine's real runners and sessions are no part of a test: only a process of the test's own HOME is seen
const PGREP = `#!/bin/bash
/usr/bin/pgrep -fl "$@" | grep -F "$HOME" | grep -qvF "/bin/pgrep"
`
// The devboard program of the test's HOME: the usage gate's ask (gate-ask) a fake, open unless $GATE_RC, $GATE_STOP pressed at each
// ask (a loop's nap ends at once), a cost when usage is asked; every other command is the real program's (tools-flight and health-check run in Rust)
const programOf = (real) => `#!/bin/sh
if [ "\$1 \$2" = 'run gate-ask' ]; then
  [ -n "\${GATE_STOP:-}" ] && : >> "\$GATE_STOP"
  exit "\${GATE_RC:-0}"
fi
if [ "\$1 \$2" = 'run usage' ]; then
  for last; do :; done
  echo "0.10 M units since \$last (1 replies)"
  exit 0
fi
exec '${real}' "\$@"
`

// The fake agy (Antigravity's CLI): <body> (JavaScript) says what it does; its call ({ bin: 'agy', cwd, argv, and what its
// function extra() adds when it has one }) in $CALLS first. Its stream on stdout is its own to print (agy -p
// --output-format stream-json: tests/fixtures/agy-stream.jsonl is a real one)
export const fakeAgy = (body) => `#!${process.execPath}
import { appendFileSync, readFileSync, readdirSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
const env = process.env
const argv = process.argv.slice(2)
appendFileSync(env.CALLS, JSON.stringify({ bin: 'agy', cwd: process.cwd(), argv, ...(typeof extra === 'function' ? extra() : {}) }) + '\\n')
${body}
`

// The fake claude: <body> (JavaScript) answers one step of $PLAN a call (the step in `step`, the steps after it left in
// $PLAN; none left: "nothing"), setting `result` (none: no result line); its call ({ cwd, argv, and what its
// function extra() adds when it has one }) in $CALLS before the step; $STOP_FILE pressed (a loop ends after its item).
// Claude Code's stream on stdout. git(dir, ...args) and commit(dir, files, subject, body) at hand
export const fakeClaude = (body) => `#!${process.execPath}
import { appendFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
const env = process.env
const argv = process.argv.slice(2)
if (env.STOP_FILE) appendFileSync(env.STOP_FILE, '')
const lines = existsSync(env.PLAN) ? readFileSync(env.PLAN, 'utf8').split('\\n').filter(Boolean) : []
writeFileSync(env.PLAN, lines.slice(1).map((l) => l + '\\n').join(''))
const step = lines[0] ?? 'nothing'
const git = (dir, ...a) => {
  const r = spawnSync('git', ['-C', dir, ...a], { encoding: 'utf8' })
  if (r.status !== 0) throw new Error('git ' + a.join(' ') + ': ' + r.stderr)
  return r.stdout.trim()
}
const commit = (dir, files, subject = 'The item', body = 'What it did, in *plain* words.\\n\\nCo-Authored-By: Someone <s@example.com>') => {
  for (const [path, text] of Object.entries(files)) {
    const full = join(dir, path)
    if (text === null) { rmSync(full); continue }
    mkdirSync(dirname(full), { recursive: true })
    writeFileSync(full, text)
  }
  git(dir, 'add', '-A')
  git(dir, 'commit', '-q', '-m', subject + (body ? '\\n\\n' + body : ''))
  return git(dir, 'rev-parse', 'HEAD')
}
appendFileSync(env.CALLS, JSON.stringify({ cwd: process.cwd(), argv, ...(typeof extra === 'function' ? extra() : {}) }) + '\\n')
let result = null
${body}
console.log(JSON.stringify({ type: 'system', subtype: 'init', session_id: 's1', model: 'claude-opus-5-5' }))
if (result) console.log(JSON.stringify({ type: 'result', result, session_id: 's1' }))
`

// This node's environment for a test's commands, without git's own (GIT_DIR, GIT_INDEX_FILE: a check run from a git
// hook has them, and a temp repo's git would follow them)
export const cleanEnv = () => Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_')))

export function write(path, text, mode) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, text)
  if (mode) chmodSync(path, mode)
}

export const read = (path) => {                       // none: ''
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}

// A temp HOME with the tools in ~/Workspace/pr-watch-tools (h.t), every build on Opus (no retry on Opus after a
// failed build or fix, unless a test says so), the health check green, and the fakes on PATH. <it>: the test
export function home(it) {
  const top = realpathSync(mkdtempSync(join(tmpdir(), 'runnerhome.')))   // /private/var: as the scripts see it
  const groups = []                                  // the process groups the test started: ended with it
  it.after(() => {
    for (const pid of groups) {
      try {
        process.kill(-pid, 'SIGKILL')
      } catch {}                                     // the group has ended already
    }
    rmSync(top, { recursive: true, force: true, maxRetries: 5 })
  })
  const t = join(top, 'Workspace', 'pr-watch-tools')
  const bin = join(top, 'bin')
  const h = {
    home: top, t, bin,
    repo: join(top, 'Workspace', 'pr-watch'),
    work: join(top, 'Workspace', 'pr-watch-work'),
    env: {},
  }
  const skip = (src) => basename(src) !== '__pycache__' && src !== join(TOOLS, 'runner', 'ts', 'tests')
  for (const part of ['runner', 'pictures', join('devboard', 'hooks')]) {   // the state files' description and
    cpSync(join(TOOLS, part), join(t, part), { recursive: true, filter: skip })    // the reader, shared with the board; what `help` loads
  }
  cpSync(join(TOOLS, 'run-queue.sh'), join(t, 'run-queue.sh'))
  write(join(t, 'board-window', 'target', 'release', 'prw-dev'), programOf(program()), 0o755)
  write(join(t, 'state', 'sessions.json'), JSON.stringify(Object.fromEntries(['', 'bugs', 'testfix', 'tools']
    .map((lane) => [lane, { plan: { model: 'opus' }, build: { model: 'opus' } }]))))
  write(join(t, 'state', 'health.json'), JSON.stringify({ green: true, at: isoSeconds(new Date()), failing: [], red_since: null }))
  mkdirSync(h.repo)                                  // the clone, where a session runs
  write(join(bin, 'tmux'), TMUX, 0o755)
  write(join(bin, 'pgrep'), PGREP, 0o755)
  write(join(bin, 'claude'), fakeClaude(''), 0o755)
  const env = cleanEnv()
  for (const k of [...TAKEN, 'STOP_FILE', 'GATE_RC', 'GATE_STOP', 'TMUX', 'TMUX_PANE']) delete env[k]
  Object.assign(env, { HOME: top, GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't',
    GIT_COMMITTER_EMAIL: 't@t', PLAN: join(top, 'plan'), CALLS: join(top, 'calls'), TMUX_LOG: join(top, 'tmux.log'),
    TMUX_ALIVE: join(top, 'alive'), TOOLS: t, PR_WATCH_REPO: h.repo, PR_WATCH_WORK: h.work,
    PATH: `${bin}:${dirname(process.execPath)}:${process.env.PATH}` })
  h.env = env
  // <cmd> <args> in a process group of its own, ended with the test; a wait over <timeout> s ends it at once and fails
  h.run = (cmd, args, { cwd = h.t, env: more = {}, input, timeout = 120 } = {}) => new Promise((done, fail) => {
    const child = spawn(cmd, args, { cwd, env: { ...h.env, ...more }, detached: true,
      stdio: [input === undefined ? 'ignore' : 'pipe', 'pipe', 'pipe'] })
    groups.push(child.pid)
    let out = ''
    let err = ''
    child.stdout.on('data', (d) => { out += d })
    child.stderr.on('data', (d) => { err += d })
    if (input !== undefined) child.stdin.end(input)
    const timer = setTimeout(() => {
      try {
        process.kill(-child.pid, 'SIGKILL')
      } catch {}
      fail(new Error(`${cmd} ${args.join(' ')}: still running after ${timeout} s\n${out}${err}\n${h.log()}`))
    }, timeout * 1000)
    child.on('close', (code, signal) => {
      clearTimeout(timer)
      done({ code: code ?? 128 + (constants.signals[signal] ?? 0), out, err })
    })
  })
  // The same, started and left running: the child, ended with the test
  h.spawn = (cmd, args, { cwd = h.t, env: more = {} } = {}) => {
    const child = spawn(cmd, args, { cwd, env: { ...h.env, ...more }, detached: true, stdio: 'ignore' })
    groups.push(child.pid)
    return child
  }
  h.runQueue = (args, how = {}) => h.run('/bin/bash', ['./run-queue.sh', ...args], how)   // as the maintainer runs it
  h.part = (args, how = {}) =>                       // one of the runner's parts alone, node found as run-queue.sh finds it
    h.run('/bin/bash', ['-c', 'T="$PWD"; . runner/ts.sh; run_node "$@"', 'part', ...args], how)
  h.ok = async (ran) => {                            // <ran> exited 0: it, else its output and queue.log said
    const r = await ran
    assert.equal(r.code, 0, r.out + r.err + h.log() + h.errs())
    return r
  }
  h.git = (dir, ...args) => {                        // git -C <dir> <args>, as the test's own HOME has it: its output
    const r = spawnSync('/usr/bin/git', ['-C', dir, ...args], { encoding: 'utf8', env: h.env })
    if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr}`)
    return r.stdout.trim()
  }
  h.claude = (body) => write(join(bin, 'claude'), fakeClaude(body), 0o755)
  h.agy = (body) => write(join(bin, 'agy'), fakeAgy(body), 0o755)
  h.plan = (...steps) => write(h.env.PLAN, steps.map((s) => s + '\n').join(''))
  h.calls = () => read(h.env.CALLS).split('\n').filter(Boolean).map((l) => JSON.parse(l))
  h.log = () => read(join(h.t, 'state', 'queue.log'))
  h.errs = () => {                                   // what the sessions said on stderr (a fake claude that failed)
    const dir = join(h.t, 'sessions')
    return existsSync(dir) ? readdirSync(dir).filter((n) => n.endsWith('.err')).map((n) => read(join(dir, n))).join('') : ''
  }
  h.tmux = () => read(h.env.TMUX_LOG)
  h.state = (name) => join(h.t, 'state', name)
  h.there = (name) => existsSync(h.state(name))
  return h
}

// The tools as a pr-watch clone's dev/ (~/Workspace/pr-watch, on main, h.t its dev/), its bare origin (h.origin) with
// main pushed; <files> in the clone first (paths from its top: text)
export function clone(h, files = {}) {
  const t = join(h.repo, 'dev')
  cpSync(h.t, t, { recursive: true })
  rmSync(h.t, { recursive: true, force: true })
  h.t = t
  h.env.TOOLS = t
  h.origin = join(h.home, 'origin.git')
  for (const [path, text] of Object.entries({ 'dev/.gitignore': 'state/\nsessions/\ninbox/\n/queue/\n', ...files })) {
    write(join(h.repo, path), text)
  }
  h.git(h.repo, 'init', '-q', '-b', 'main')
  h.git(h.repo, 'add', '-A')
  h.git(h.repo, 'commit', '-q', '-m', 'start')
  h.git(h.home, 'init', '-q', '--bare', '-b', 'main', h.origin)
  h.git(h.repo, 'remote', 'add', 'origin', h.origin)
  h.git(h.repo, 'push', '-q', '-u', 'origin', 'main')
  h.env.ORIGIN = h.origin
  return h
}

// A session's prompt after runner/charter.md, which opens every runner session's prompt (runner/ts/session.ts)
export function afterCharter(prompt) {
  const charter = read(join(TOOLS, 'runner', 'charter.md')).trim() + '\n\n'
  assert.ok(prompt.startsWith(charter), prompt.slice(0, 80))
  return prompt.slice(charter.length)
}

// A session's task: its prompt without the screen rule every runner session gets after it (board-window/src/session/texts.rs)
export const task = (prompt) => prompt.split("\n\nNothing on the maintainer's screen ")[0]
