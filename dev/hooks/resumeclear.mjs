// The resume after /clear's reads and the child it starts (resumeclear.ts says what it does): the hook's JSON on stdin,
// Claude Code's session records (<CLAUDE_CONFIG_DIR or ~/.claude>/sessions/<pid>.json), this hook's parent processes,
// the notes, /settle's hand-over (state/settle-handover.md, removed once handed). Run as run-queue.sh resume-after-clear [notes] (runner/ts/tools/resume-after-clear.mjs); the child is the
// same tool with --send. Anything failing: nothing said, exit 0
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync, rmSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { folders } from '../runner/ts/world.mjs'
import { NAME, ownName, resumeOutput, SEND_SCRIPT, topBlock } from './resumeclear.ts'

const CLI = fileURLToPath(new URL('../runner/ts/cli.mjs', import.meta.url))

// The detached child: wait, then type "resume" into the terminal
function sender() {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, Number(process.env.RESUME_DELAY || 2) * 1000)
  const fake = process.env.RESUME_SENDER
  if (fake) spawnSync(fake, ['resume'], { timeout: 30000 })
  else spawnSync('/usr/bin/osascript', ['-e', SEND_SCRIPT, 'resume', NAME], { stdio: 'ignore', timeout: 30000 })
}

// The child in its own session with no pipes, so the hook exits at once and the child outlives it
function startSender() {
  spawn(process.execPath, ['--no-warnings', CLI, 'resume-after-clear', '--send'], { detached: true, stdio: 'ignore' }).unref()
}

function records() {
  const folder = join(process.env.CLAUDE_CONFIG_DIR || join(homedir(), '.claude'), 'sessions')
  const found = new Map()
  for (const name of readdirSync(folder)) {
    try {
      const r = JSON.parse(readFileSync(join(folder, name), 'utf8'))
      const pid = Math.trunc(Number(r.pid))
      if (Number.isFinite(pid)) found.set(pid, r)
    } catch {
      // not a record
    }
  }
  return found
}

// This hook's parent processes, nearest first: the Claude session that ran it is one of them
function* ancestors() {
  let pid = process.ppid
  while (pid > 1) {
    yield pid
    pid = Number(spawnSync('/bin/ps', ['-o', 'ppid=', '-p', String(pid)], { encoding: 'utf8' }).stdout.trim() || 0)
  }
}

export function main(args) {
  if (args.length === 1 && args[0] === '--send') {
    try {
      sender()
    } catch {
      // nothing typed
    }
    return 0
  }
  try {
    const hook = JSON.parse(readFileSync(0, 'utf8'))
    if (hook.source !== 'clear' || ownName(hook.session_id || '', records(), ancestors()) !== NAME) return 0
    const { t, s } = folders()
    const notes = join(t, 'notes', 'resume-here.md')
    const settled = join(s, 'settle-handover.md')
    const handover = existsSync(settled) ? readFileSync(settled, 'utf8') : ''
    console.log(resumeOutput(notes, topBlock(readFileSync(args[0] ?? notes, 'utf8')), handover))
    if (handover) rmSync(settled, { force: true })
    startSender()
  } catch {
    // never blocks
  }
  return 0
}
