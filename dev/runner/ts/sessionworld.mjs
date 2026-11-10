// One Claude or Antigravity session's world (runner/ts/session.ts), read and written for real: the lane's settings
// (run-queue.sh settings), the answer files in sessions/, claude itself with its stream through board-window/src/cmds/livestream.rs, what it
// cost (the tool usage, Rust's: cmds/usage), the file its caller reads its end from, the screen guard in the tools' runner/; the waits
// are waitsworld.mjs's. Its folders: world.mjs's folders(); <dir>: the folder the session runs in.
import { execFileSync, spawn } from 'node:child_process'
import { appendFileSync, closeSync, mkdirSync, openSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { backAt, ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { JOBS } from '../../devboard/hooks/reader/sessionsettings.ts'
import { poolName, quotaOf } from './agy.ts'
import { missed, noMiss, rest } from './antigravity.mjs'
import { creditUsedUp, withApiKey } from './apikey.mjs'
import { tellSession } from './flowworld.mjs'
import { endLeftovers } from './leftoversworld.mjs'
import { guardSettings } from './screen.ts'
import { mcpWithout, session, settingsOf } from './session.ts'
import { settingsAt } from './tools/settings.mjs'
import { waitsWorld } from './waitsworld.mjs'
import { BUILD_ENV, exited, fileStamp, fillPrompt, readText, sayer, testSweep, tool } from './world.mjs'

// claude <args> in <dir> (bin: agy, Antigravity's: no input, never the API key), its stream into cli.mjs live <answer>
// <label> (board-window/src/cmds/livestream.rs; both children of this node, as the board's Watch finds them: live names the session), its
// stderr added to <answer>.err, its pid in <answer>.pid while it runs (the dev board's Pause and Stop end it by that
// pid); WHO: who a lock its commands hold names (a doctor's push)
async function runClaude(f, dir, answer, label, args, bin = 'claude') {
  const live = spawn(process.execPath, ['--no-warnings', join(f.t, 'runner', 'ts', 'cli.mjs'), 'live', answer, label],
    { stdio: ['pipe', 'inherit', 1] })            // its errors on the tmux pane, as from bash
  const err = openSync(answer + '.err', 'a')
  const own = { ...process.env, ...BUILD_ENV, WHO: f.who, QUEUE_NO_FOLD: '1' }   // a runner's session adds with no fold question
  const { env, line } = bin === 'agy' ? { env: own, line: '' }
    : withApiKey(own,
       settingsAt(f.t, [...(label in JOBS ? ['--job', label] : [f.lane]), '--source']))   // the API credit for a runner or job on it
  if (line) appendFileSync(f.log, `${ymdhm(new Date())} ${f.tag}${line} (${label})\n`)
  const claude = spawn(bin, args, { cwd: dir, stdio: [bin === 'agy' ? 'ignore' : 'inherit', live.stdin, err], env })
  closeSync(err)
  live.stdin.destroy()                              // claude has its own end of the pipe: live reads to its end
  claude.once('error', (e) => appendFileSync(answer + '.err', `${bin}: ${e.message}\n`))
  if (claude.pid) writeFileSync(answer + '.pid', claude.pid + '\n')
  await Promise.all([exited(claude), exited(live)])
  rmSync(answer + '.pid', { force: true })
  endLeftovers(dir, `${f.lane || 'queue'} ${label} session`, sayer(f), f.t)   // what it started and left running
  testSweep(f.log, dir)                             // and what its killed tests left in the temp folder
}

// The full sha of commit <sha> in <dirs>: itself when it is one; a folder's HEAD when only that starts with <sha>'s
// first 9 characters; '' when it is no commit (a made-up sha: git cat-file fails)
function commitIn(dirs, sha) {
  const git = (cwd, ...args) => {
    try {
      return execFileSync('git', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()
    } catch {
      return ''
    }
  }
  if (!/^[0-9a-f]{4,40}$/i.test(sha)) return ''
  if (git(dirs[0], 'cat-file', '-t', sha) === 'commit') return git(dirs[0], 'rev-parse', `${sha}^{commit}`)
  if (sha.length < 9) return ''
  const start = sha.slice(0, 9).toLowerCase()
  return dirs.map((d) => git(d, 'rev-parse', 'HEAD')).find((h) => h.startsWith(start)) ?? ''
}

// The MCP servers in the user's ~/.claude.json ({} when none or unreadable)
function userServers() {
  try {
    return JSON.parse(readText(join(homedir(), '.claude.json'))).mcpServers ?? {}
  } catch {
    return {}
  }
}

// The SessionWorld of runner/ts/session.ts; <got>: the file its caller reads the session's end from ('': the part
// that runs it waits for it itself). One that holds a lock (a rebase in a push holds the ship lock) finishes first:
// its runner's own Pause neither ends nor holds it, so the other runner's push never waits on it; the top line's does
export function sessionWorld(given, dir, got) {
  const f = given.held ? { ...given, pauses: '' } : given
  return {
    ...waitsWorld(f),
    charter: readText(join(f.t, 'runner', 'charter.md')),
    lane: f.lane,
    pauses: f.pauses ?? '',
    held: f.held,
    guard: guardSettings(f.t),
    mcp: mcpWithout(userServers()),
    now: () => new Date(),
    settings: (stage, size) => settingsOf(tool('settings', ...(stage in JOBS ? ['--job', stage] : [f.lane, '--stage', stage,
      ...(size ? ['--size', size] : [])]), '--says-default').out),
    answerFile: (label) => {
      mkdirSync(join(f.t, 'sessions'), { recursive: true })
      return join(f.t, 'sessions', `${fileStamp(new Date())}-${label}.txt`)
    },
    started: (answer) => {                          // node failing after this: its caller does not run it again
      if (got) writeFileSync(got, answer + '\n')
    },
    write: (path, text) => writeFileSync(path, text),
    read: readText,
    claude: (answer, label, args, bin) => runClaude(f, dir, answer, label, args, bin),
    source: (pool, stage = '') => settingsAt(f.t, [...(stage in JOBS ? ['--job', stage] : [f.lane]), '--source'], pool),
    agyNote: readText(join(f.t, 'runner', 'prompt-agy.md')),
    agyQuota: (pool) => quotaOf(readText(join(f.s, '.progress-quota.json')), pool, new Date()),
    agySkipped: (pool, q) => {                      // rests until the limit's refill, like a refusal; the line says the percent
      const first = rest(f.s, q.until, new Date(), pool)
      const line = `${poolName(pool)} skipped: ${q.percent} % of ${q.of} left \u00b7 back ${backAt(new Date(q.until * 1000))}`
      if (first) sayer(f)(`  ${line}`)
    },
    agyRefused: (words, until, pool, left) => {           // its pool rests until then, every runner; said once, by the one that began it
      const first = rest(f.s, until, new Date(), pool)
      const name = poolName(pool)
      sayer(f)(`  ${name} refused${left === undefined ? '' : ` at ${left} % left`}: ${words} \u00b7 back ${backAt(new Date(until * 1000))}`)
      if (first) tellSession('pr-watch-dev', `${name} refused: back to it ${backAt(new Date(until * 1000))}`, f.s)
    },
    agyMissed: (pool) => missed(f.s, pool),
    agyOk: (pool) => noMiss(f.s, pool),
    creditUsedUp: (label) => {                         // said once: only the runner that took the flag off tells it
      if (settingsAt(f.t, [...(label in JOBS ? ['--job', label] : [f.lane]), '--source']) !== 'api' || !creditUsedUp(f.s)) return   // a runner not on the credit leaves it on
      const line = 'API credit used up: back on the subscription'
      appendFileSync(f.log, `${ymdhm(new Date())} ${f.tag}${line}\n`)
      tellSession('pr-watch-dev', line, f.s)
    },
    commitOf: (sha) => commitIn([dir, f.fix, f.dev].filter(Boolean), sha),
    usage: (sids) => sids.length ? tool('usage', '--session', ...sids).out : '0.00 M units (0 replies)',
  }
}

// A Claude session in <dir> for a part that runs in node (the errors loop, the groom): session(<task>, <label>, <opts>),
// the paths in its task this clone's (world.mjs's fillPrompt)
export const sessionIn = (f, dir, ends = '') => (task, label, opts) =>   // <ends>: the runner's STOP file, which ends
  session(sessionWorld(f, dir, ''), fillPrompt(task, f), label, { ...opts, ends })           // a wait while paused
