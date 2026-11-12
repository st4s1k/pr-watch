// One runner session, started from node's loops and jobs: the session itself runs in Rust (`prw-dev run session`,
// board-window/src/session/), which waits until it may start, runs claude or agy with its stream through live, and writes how
// it ended as JSON. This file only starts it and reads that end. Its folders: world.mjs's folders(); <dir>: the folder the
// session runs in.
import { spawn } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { exited, fillPrompt } from './world.mjs'

const CLI = fileURLToPath(new URL('./cli.mjs', import.meta.url))   // this code's own, as world.mjs's tool runs one

// What the session's caller says, as the flags of `prw-dev run session` (session.ts's SessionOpts)
const flagsOf = (opts) => [
  ...(opts.size ? ['--size', opts.size] : []),
  ...(opts.retry ? ['--retry'] : []),
  ...(opts.settings ? ['--model', opts.settings.model, '--effort', opts.settings.effort] : []),
  ...(opts.plans?.length ? ['--plans', opts.plans.join(' ')] : []),
  ...(opts.before?.length ? ['--before', opts.before.join(' ')] : []),
  ...(opts.ends ? ['--ends', opts.ends] : []),
  ...(opts.overFile ? ['--over', opts.overFile] : []),
  ...(opts.noWait ? ['--no-wait'] : []),
]

// What a session's process gets of <f>: the tools root, the lock its caller holds, its name in a lock, and this node's pid (it
// ends itself once its loop is gone)
const sessionEnv = (f) => ({ ...process.env, PR_WATCH_TOOLS: f.t, HELD: f.held ?? '', WHO: f.who, PRW_SESSION_LOOP: String(process.pid) })

// One session of <task> named <label> in <dir>, until it answers or stops for good: how it ended (session.ts's SessionEnd).
// Started with spawn, not spawnSync, because a ship runs beside a build. <f>'s tag, Pause, lock and name in a lock go with it
// (a doctor's are not its lane's), and this node's pid: the session ends itself once its loop is gone. <started>: the file
// that gets its answer file's path at each start ('' none). One that holds a lock finishes first: its runner's own Pause
// neither ends nor holds it (the Rust side reads HELD so). <opts.settings>: its model and effort; its workflows are not passed
export async function runSession(f, dir, task, label, opts = {}, started = '') {
  const folder = mkdtempSync(join(tmpdir(), 'pr-watch-session.'))
  const end = join(folder, 'end.json')
  try {
    const words = ['--no-warnings', join(f.t, 'runner', 'ts', 'cli.mjs'), 'session', label, dir, end, task, ...flagsOf(opts),
      ...(started ? ['--started', started] : []), '--tag', f.tag, '--pauses', f.pauses ?? '']
    const child = spawn(process.execPath, words, { stdio: 'inherit', env: sessionEnv(f) })
    const code = await exited(child)
    let text = ''
    try {
      text = readFileSync(end, 'utf8')
    } catch { /* no end written: said below */ }
    if (code !== 0 || !text) throw new Error(`the session's part failed in prw-dev (exit ${code})`)
    return JSON.parse(text)
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}

// A session in <dir> for a part that runs in node (the loops, the errors loop): (<task>, <label>, <opts>), the
// paths in its task this clone's (world.mjs's fillPrompt); <ends>: the runner's stop, which ends a wait while paused
export const sessionIn = (f, dir, ends = '') => (task, label, opts) =>
  runSession(f, dir, fillPrompt(task, f), label, { ...opts, ends })
