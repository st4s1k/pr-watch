// run-queue.sh follow <pid> [<label>]: a runner's Claude session followed live in a Ghostty window of its own (the dev
// board's Session; devboard hooks/register.tsx opens it). Its transcript found from the pid, what is there shown, then
// each step as it comes, until the session's process is gone; Enter closes the window (runner/ts/follow.ts says each)
import { closeSync, existsSync, fstatSync, openSync, readdirSync, readFileSync, readSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { BOLD, DIM, END, IDLE, linesOf, title } from '../follow.ts'

export const USAGE = {
  args: '<pid> [<label>]',
  help: "a runner's Claude session followed live in a window of its own (the board's Session): what is there shown, then each step as it\n" +
    "comes, until the session's process is gone; Enter closes the window.",
}

const sleep = (s) => new Promise((done) => setTimeout(done, s * 1000))

// The session's transcript (~/.claude/projects/<folder>/<session id>.jsonl), null while it has none
export function transcriptOf(home, pid) {
  let sid
  try {
    sid = JSON.parse(readFileSync(join(home, '.claude', 'sessions', `${pid}.json`), 'utf8'))?.sessionId
  } catch {
    return null
  }
  if (!sid) return null
  const projects = join(home, '.claude', 'projects')
  let folders = []
  try {
    folders = readdirSync(projects)
  } catch { /* none */ }
  const found = folders.map((d) => join(projects, d, `${sid}.jsonl`)).find((p) => existsSync(p))
  return found ?? null
}

// What <path> holds from byte <seen> on
function readFrom(path, seen) {
  const fd = openSync(path, 'r')
  try {
    const size = fstatSync(fd).size
    if (size <= seen) return Buffer.alloc(0)
    const got = Buffer.alloc(size - seen)
    const n = readSync(fd, got, 0, got.length, seen)
    return got.subarray(0, n)
  } finally {
    closeSync(fd)
  }
}

// What <path> holds, then each line as it comes, until alive() is false and nothing came for <idle> seconds
export async function follow(path, alive, write, wait = sleep, idle = IDLE) {
  let seen = 0
  let rest = Buffer.alloc(0)
  let quiet = 0
  for (;;) {
    const got = readFrom(path, seen)                // bytes: a line cut mid-letter waits whole for its end
    seen += got.length
    rest = Buffer.concat([rest, got])
    const whole = []
    for (let at = rest.indexOf(10); at >= 0; at = rest.indexOf(10)) {
      whole.push(rest.subarray(0, at))
      rest = rest.subarray(at + 1)
    }
    for (const line of whole) {
      let entry
      try {
        entry = JSON.parse(line.toString('utf8'))
      } catch {
        continue
      }
      if (!entry || typeof entry !== 'object' || Array.isArray(entry)) continue
      for (const out of linesOf(entry)) write(out)
    }
    quiet = whole.length ? 0 : quiet + 0.5
    if (!alive() && quiet >= idle) {
      write('')
      write(BOLD + '— the session ended —' + END)
      return
    }
    await wait(0.5)
  }
}

const running = (pid) => {
  try {
    return process.kill(Number(pid), 0)
  } catch {
    return false
  }
}

const print = (line) => console.log(line)

// Whether <pid> is an `agy -p` session (the command starts with agy: a runner's session of Antigravity's)
const agyPid = (pid) => /^\/?(?:\S*\/)?agy -p /.test((spawnSync('/bin/ps', ['-o', 'command=', '-p', pid], { encoding: 'utf8' }).stdout ?? '').trim())

// The window's whole life: the header, the session followed, then Enter closes it. Ctrl+C or ⌘W close the window
// alone: the session runs in its own runner, and this only reads its transcript
export async function main(args) {
  const [pid = '', label = ''] = args
  const home = process.env.HOME || homedir()
  const closed = () => {
    print('\n' + DIM + 'Closed. The session goes on: this window only showed it.' + END)
    process.exit(0)
  }
  process.on('SIGINT', closed)
  if (process.stdout.isTTY) process.stdout.write(title(pid, label))
  print(BOLD + 'Session · pid ' + pid + END + DIM + ' · read only: this window only shows it; Ctrl+C or ⌘W close it, ' +
    'the session goes on' + END + '\n')
  if (agyPid(pid)) {                                // its steps are in Watch: it keeps no transcript
    print('Antigravity keeps no transcript here: Watch shows this session\'s steps')
    return await closeOnEnter(closed)
  }
  let path = transcriptOf(home, pid)
  while (path === null && /^\d+$/.test(pid) && running(pid)) {
    await sleep(1)
    path = transcriptOf(home, pid)
  }
  if (path === null) print('No transcript for pid ' + pid + ': the session ended, or it is no Claude session.')
  else await follow(path, () => /^\d+$/.test(pid) && running(pid), print)
  return await closeOnEnter(closed)
}

// Enter closes the window
async function closeOnEnter(closed) {
  const rl = createInterface({ input: process.stdin, output: process.stdout })
  rl.on('SIGINT', closed)
  rl.on('close', closed)                            // the end of its input: as Python's EOFError
  await new Promise((done) => rl.question(DIM + '\nEnter closes this window.' + END, done))
  rl.removeListener('close', closed)
  rl.close()
  return 0
}
