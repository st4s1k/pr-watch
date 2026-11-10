// A made-up clone with a bare origin for the tests of the queue folder (runner/ts/queuedir.mjs and the tools that use
// it): a git repo on main whose dev/ holds work.md, pushed to origin; another clone of the same origin on request. The
// tools run in a node of their own with PR_WATCH_TOOLS on the clone's dev/ and PR_WATCH_REPO on the clone. Nothing real
// is read or written.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { program } from './boardkit.mjs'
import { tempDir } from './tempdir.mjs'

export const WORK = '# Tools queue\n\n## Queue (in order)\n\n## Done\n'
export const IDENTITY = { GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t' }
const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const QUEUEDIR = new URL('../queuedir.mjs', import.meta.url).href
const TAKEN = ['LANE', 'HELD', 'WHO', 'PR_WATCH_REPO', 'PR_WATCH_WORK', 'PR_WATCH_TOOLS']   // the runner's own, never a test's

// The devboard program of the tools folder <tools>, as the runner finds it (prw-dev): the real one (built once), which runs the
// queue folder's moves in Rust; the same stand-in as homekit.mjs's
export function standIn(tools) {
  const file = join(tools, 'board-window', 'target', 'release', 'prw-dev')
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, `#!/bin/sh\nexec '${program()}' "$@"\n`, { mode: 0o755 })
}

export function git(folder, ...args) {
  const done = spawnSync('git', ['-C', folder, ...args], { encoding: 'utf8', env: { ...process.env, ...IDENTITY } })
  if (done.status) throw new Error(`git ${args.join(' ')}: ${done.stderr}`)
  return done.stdout.trim()
}

export const item = (title, size = 'S', kind = 'bug', extra = '') => `**${title}** *(${size} · ${kind})* Words of ${title}.\n${extra}`

// The environment of a tool run for the tools root <tools> (its clone: the folder around it), with <extra>
export function envOf(tools, extra = {}) {
  const env = { ...process.env, ...IDENTITY }
  for (const k of TAKEN) delete env[k]
  return { ...env, PR_WATCH_TOOLS: tools, PR_WATCH_REPO: dirname(tools), ...extra }
}

// A clone of a made-up origin, its dev/ holding <workMd>, for the test <it>
export function queueClone(it, workMd = WORK) {
  const tmp = realpathSync(tempDir(it, 'queue'))
  const origin = join(tmp, 'origin.git')
  spawnSync('git', ['init', '-q', '--bare', '-b', 'main', origin])
  const clone = join(tmp, 'clone')
  const tools = join(clone, 'dev')
  mkdirSync(tools, { recursive: true })
  git(clone, 'init', '-q', '-b', 'main')
  writeFileSync(join(tools, 'work.md'), workMd)
  writeFileSync(join(tools, '.gitignore'), 'state/\n/queue/\ninbox/\n')
  git(clone, 'add', '-A')
  git(clone, 'commit', '-q', '-m', 'start')
  git(clone, 'remote', 'add', 'origin', origin)
  git(clone, 'push', '-q', '-u', 'origin', 'main')
  const state = (dev) => {
    mkdirSync(join(dev, 'state'), { recursive: true })
    writeFileSync(join(dev, 'state', 'queue.log'), '')
    standIn(dev)
  }
  state(tools)
  const k = {
    tmp, origin, clone, tools,
    // run-queue.sh <name> <args> in that clone: { status, stdout, stderr }
    run: (name, args = [], dev = tools, extra = {}) => spawnSync(process.execPath, ['--no-warnings', CLI, name, ...args],
      { encoding: 'utf8', env: envOf(dev, extra) }),
    // node <code> with queuedir.mjs as q, in that clone: what it printed
    node: (code, dev = tools) => {
      const ran = spawnSync(process.execPath, ['--no-warnings', '--input-type=module', '-e',
        `import * as q from '${QUEUEDIR}'\n${code}`], { encoding: 'utf8', env: envOf(dev) })
      if (ran.status) throw new Error(ran.stderr)
      return ran.stdout.trim()
    },
    // An item added and saved the way queue-add does, in that clone: true when it is on origin
    add: (name, text, dev = tools) =>
      k.node(`q.add('tools', ${JSON.stringify(name)}, ${JSON.stringify(text)}); console.log(q.save('added: ${name}'))`, dev),
    // Another Mac: a clone of the same origin; its dev/ folder
    secondClone: () => {
      const other = join(tmp, 'other')
      spawnSync('git', ['clone', '-q', origin, other])
      state(join(other, 'dev'))
      return join(other, 'dev')
    },
    read: (...path) => readFileSync(join(...path), 'utf8'),
    write: (name, text) => {
      const path = join(tmp, name)
      writeFileSync(path, text)
      return path
    },
    // The file names of <lane> in the queue folder, by name
    folder: (lane = 'tools', dev = tools) => {
      const where = join(dev, 'queue', lane)
      return existsSync(where) ? readdirSync(where).sort() : []
    },
    // The item files of origin's `queue` branch for <lane>
    onOrigin: (lane = 'tools') => spawnSync('git', ['-C', origin, 'ls-tree', '--name-only', `queue:${lane}/`],
      { encoding: 'utf8' }).stdout.split(/\s+/).filter(Boolean).sort(),
    log: () => k.read(tools, 'state', 'queue.log'),
  }
  return k
}
