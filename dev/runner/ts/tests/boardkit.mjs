// The Rust program the runner reads the board with (board-window progress), run on the saved state folders of
// board-window/tests/progress/ (a normal day, builds waiting for room, a paused lane with parked items): a temp tools folder
// above a git repo made from the case's releases.txt, the built program linked in as the runner finds it, and the
// environment that stands in for the Mac (the clock, ps, tmux's panes, Claude's home). The twin of the Rust tests'
// Case (board-window/tests/common/progress.rs). Never the live state/.
import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const CRATE = fileURLToPath(new URL('../../../board-window', import.meta.url))
const OUTSIDE = ['expected.txt', 'room.json', 'releases.txt', 'ps.txt', 'panes.txt', 'now.txt']   // what stands in for the Mac

let built = null
// Builds the release program (a no-op when it is up to date), once for the test file; its path
export function program() {
  if (built) return built
  const cargo = join(process.env.HOME || homedir(), '.cargo', 'bin', 'cargo')
  const ran = spawnSync(cargo, ['build', '--release', '--quiet', '--manifest-path', join(CRATE, 'Cargo.toml')], { encoding: 'utf8' })
  if (ran.status !== 0) throw new Error(`cargo build --release: ${ran.stderr}`)
  return (built = join(CRATE, 'target', 'release', 'board-window'))
}

const git = (dir, when, ...args) => {
  const ran = spawnSync('git', ['-C', dir, '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', ...args], { encoding: 'utf8',
    env: { ...process.env, GIT_AUTHOR_DATE: when, GIT_COMMITTER_DATE: when, GIT_AUTHOR_NAME: 't', GIT_COMMITTER_NAME: 't',
      GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_EMAIL: 't@t' } })
  if (ran.status !== 0) throw new Error(`git ${args.join(' ')}: ${ran.stderr}`)
  return ran.stdout.trim()
}

// The case <name> as a tools folder of its own: `t` the folder, `env` what stands in for the Mac (set it in process.env for
// the run, or hand it to the program), `source` the case's folder. <link>: the built program is linked in (false: none there)
export function caseWorld(name, { link = true } = {}) {
  const source = join(CRATE, 'tests', 'progress', name)
  const root = mkdtempSync(join(tmpdir(), `board-${name}.`))
  const t = join(root, 'dev')
  mkdirSync(t)
  git(root, '2026-10-31T00:00:00', 'init', '-q')
  cpSync(source, t, { recursive: true, filter: (from) => !OUTSIDE.includes(from.slice(source.length + 1)) })
  const now = readFileSync(join(source, 'now.txt'), 'utf8').trim()
  const day = now.split('T')[0]
  const log = join(t, 'state', 'queue.log')
  let text = existsSync(log) ? readFileSync(log, 'utf8') : ''
  let n = 0
  for (const line of readFileSync(join(source, 'releases.txt'), 'utf8').split('\n').filter(Boolean)) {
    const [tag, time, ...subjects] = line.split('\t')
    const when = `${day}T${time}:00`
    for (const subject of subjects) {
      writeFileSync(join(root, `app${n}.txt`), subject)
      git(root, when, 'add', `app${n++}.txt`)
      git(root, when, 'commit', '-q', '-m', subject)
    }
    git(root, when, 'tag', tag)
    text = text.split(`{sha:${tag}}`).join(git(root, when, 'rev-parse', '--short=7', tag))   // the log names a commit by its release
  }
  if (existsSync(log)) writeFileSync(log, text)
  if (link) symlinkSync(CRATE, join(t, 'board-window'))
  const env = { PRW_NOW: now, PRW_PS: join(source, 'ps.txt'), PRW_PANES: join(source, 'panes.txt'), HOME: join(t, 'home'), PR_WATCH_WORK: join(t, 'work') }
  return { t, root, source, env }
}

// <env> in process.env while <run> runs (the program is handed this process's environment), then as it was
export function withEnv(env, run) {
  const was = Object.fromEntries(Object.keys(env).map((k) => [k, process.env[k]]))
  Object.assign(process.env, env)
  try {
    return run()
  } finally {
    for (const [k, v] of Object.entries(was)) {
      if (v === undefined) delete process.env[k]
      else process.env[k] = v
    }
  }
}
