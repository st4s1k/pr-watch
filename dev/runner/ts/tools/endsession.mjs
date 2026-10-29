// run-queue.sh endsession <pid> <session id|runner> [...]: the dev board window's End and Clean up on its Sessions card; each pid
// ended only while it is still that session (runner/ts/endsession.ts)
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { CLAUDE, seconds, statusOf, still, USAGE as SAYS } from '../endsession.ts'

export const USAGE = {
  args: '<pid> <session id|runner> [<pid> <session id|runner> ...]',
  help: "the board's End and Clean up on its Sessions card: each pid ended only while it is still that session\n" +
    "(runner: a runner's session, which keeps no record: ended while a claude runs by that pid).",
}

const RUNNER = 'runner'   // in place of a session id: the board window's End on a runner's session

const configDir = () => process.env.CLAUDE_CONFIG_DIR || join(process.env.HOME || homedir(), '.claude')

// The session record of <pid>, {} when none or half-written
function record(pid) {
  try {
    const r = JSON.parse(readFileSync(join(configDir(), 'sessions', `${pid}.json`), 'utf8'))
    return r && typeof r === 'object' && !Array.isArray(r) ? r : {}
  } catch {
    return {}
  }
}

// How long the claude process <pid> has run, in seconds; null when no claude runs by that pid
function claudeFor(pid) {
  const out = (spawnSync('/bin/ps', ['-o', 'etime=,command=', '-p', pid], { encoding: 'utf8' }).stdout ?? '').trim()
  const at = out.indexOf(' ')
  const [etime, command] = at < 0 ? [out, ''] : [out.slice(0, at), out.slice(at + 1)]
  return CLAUDE.test(command.trim()) ? seconds(etime) : null
}

// Whether <pid> is the session to end: <sid> "runner" is a runner's `claude -p` session (it keeps no record): a claude
// runs by the pid; else the record names <sid> (runner/ts/endsession.ts)
const is = (pid, sid) => sid === RUNNER ? claudeFor(pid) !== null : still(record(pid), sid, claudeFor(pid), Date.now() / 1000)

// One line for <pid>: ended, gone or failed
function end(pid, sid) {
  if (!is(pid, sid)) return 'gone ' + pid
  try {
    if (!/^\s*[+-]?\d+\s*$/.test(pid)) throw new Error(`invalid literal for int() with base 10: '${pid}'`)
    process.kill(Number(pid), 'SIGTERM')
  } catch (error) {
    return `failed ${pid}: ${error.message}`
  }
  return 'ended ' + pid
}

export function main(args) {
  if (!args.length || args.length % 2) {
    console.error(SAYS)
    return 2
  }
  const lines = []
  for (let i = 0; i < args.length; i += 2) lines.push(end(args[i], args[i + 1]))
  console.log(lines.join('\n'))
  return statusOf(lines)
}
