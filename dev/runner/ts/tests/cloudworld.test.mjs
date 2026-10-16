// The cloud build's real world (runner/ts/cloudworld.mjs) in a temp folder: the lane's cloud setting read by
// runner/settings.py, a made-up claude first on PATH for `claude --cloud` (what it was given, what it printed), and git
// against a bare origin of its own: the branch looked for with ls-remote, taken into the item's worktree, deleted from
// origin. Nothing real starts. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { cloudWorld } from '../cloudworld.mjs'
import { tempDir } from './tempdir.mjs'

const RUNNER = join(dirname(fileURLToPath(import.meta.url)), '..', '..')   // the tools' runner/
const LINK = 'https://claude.ai/code/session_01abc'
const git = (folder, ...args) => spawnSync('git', ['-C', folder, '-c', 'user.name=t', '-c', 'user.email=t@t', ...args],
  { encoding: 'utf8' })

// A tools root with the settings' two files, a bare origin, the clone and the item's worktree on tools/x
function world(it) {
  const home = tempDir(it, 'cloudworld')
  const t = join(home, 'tools')
  mkdirSync(join(t, 'runner'), { recursive: true })
  for (const name of ['settings.py', 'paths.py']) copyFileSync(join(RUNNER, name), join(t, 'runner', name))
  writeFileSync(join(t, 'runner', 'prompt-cloud.md'), 'CLOUD {BRANCH}\n')
  const origin = join(home, 'origin.git')
  const repo = join(home, 'clone')
  const wt = join(home, 'wt')
  git(home, 'init', '-q', '--bare', '-b', 'main', origin)
  git(home, 'clone', '-q', origin, repo)
  git(repo, 'commit', '-q', '--allow-empty', '-m', 'main')
  git(repo, 'push', '-q', 'origin', 'HEAD:main')
  git(repo, 'worktree', 'add', '-q', '-b', 'tools/x', wt)
  return { home, t, origin, repo, wt, w: cloudWorld({ t, lane: 'tools' }, repo, wt) }
}

test('the cloud setting: off unless the board set it on for this lane', (it) => {
  const { t, w } = world(it)
  assert.equal(w.cloudOn(), false)
  mkdirSync(join(t, 'state'), { recursive: true })
  writeFileSync(join(t, 'state', 'sessions.json'), JSON.stringify({ tools: { cloud: true }, bugs: { cloud: false } }))
  assert.equal(w.cloudOn(), true)
  assert.equal(w.cloudNote(), 'CLOUD {BRANCH}\n')
})

test('claude --cloud gets the task in the clone; its link read; one that fails says why', (it) => {
  const { home, repo, w } = world(it)
  const bin = join(home, 'bin')
  mkdirSync(bin)
  const claude = join(bin, 'claude')
  writeFileSync(claude, `#!/bin/bash\nprintf '%s\\n' "$@" > "${home}/args"\npwd > "${home}/cwd"\n` +
    `[ -n "$FAIL" ] && { echo "error: not logged in" >&2; exit 1; }\necho "Created cloud session: abc"\necho "${LINK}"\n`)
  chmodSync(claude, 0o755)
  const path = process.env.PATH
  process.env.PATH = `${bin}:${path}`
  try {
    assert.deepEqual(w.startCloud('the task'), { link: LINK, why: '' })
    assert.equal(readFileSync(join(home, 'args'), 'utf8'), '--cloud\nthe task\n')
    assert.equal(readFileSync(join(home, 'cwd'), 'utf8').trim(), spawnSync('pwd', ['-P'], { cwd: repo, encoding: 'utf8' }).stdout.trim())
    process.env.FAIL = '1'
    assert.deepEqual(w.startCloud('the task'), { link: '', why: 'error: not logged in' })
  } finally {
    process.env.PATH = path
    delete process.env.FAIL
  }
})

test('claude --cloud wants a terminal and stays open: it gets one, its link is read, and it is closed after',
  { skip: spawnSync('tmux', ['-V']).status !== 0 && 'no tmux here' }, (it) => {
    const { home, w } = world(it)
    const bin = join(home, 'bin')
    mkdirSync(bin)
    writeFileSync(join(bin, 'claude'), `#!/bin/bash\n[ -t 1 ] || { echo "Error: --cloud requires an interactive terminal."; exit 1; }\n` +
      `echo "$$" > "${home}/pid"\necho "${LINK}"\nsleep 600\n`)
    chmodSync(join(bin, 'claude'), 0o755)
    const path = process.env.PATH
    process.env.PATH = `${bin}:${path}`
    const started = Date.now()
    try {
      assert.deepEqual(w.startCloud('the task'), { link: LINK, why: '' })
    } finally {
      process.env.PATH = path
    }
    assert.ok(Date.now() - started < 30000)
    const pid = readFileSync(join(home, 'pid'), 'utf8').trim()
    assert.notEqual(spawnSync('kill', ['-0', pid]).status, 0)   // its window closed with it
  })

test('the cloud branch: looked for on origin, taken into the item\'s branch, deleted from origin', (it) => {
  const { home, origin, wt, w } = world(it)
  assert.equal(w.remoteSha('cloud/x'), '')
  const cloud = join(home, 'cloud')                  // the cloud session's own clone pushes its branch
  git(home, 'clone', '-q', origin, cloud)
  git(cloud, 'checkout', '-q', '-b', 'cloud/x')
  writeFileSync(join(cloud, 'built.txt'), 'built\n')
  git(cloud, 'add', 'built.txt')
  git(cloud, 'commit', '-q', '-m', 'The item')
  git(cloud, 'push', '-q', 'origin', 'cloud/x')
  const sha = git(cloud, 'rev-parse', 'HEAD').stdout.trim()
  assert.equal(w.remoteSha('cloud/x'), sha)
  assert.equal(w.takeCloud('cloud/x', sha), true)
  assert.equal(git(wt, 'rev-parse', 'HEAD').stdout.trim(), sha)
  assert.equal(git(wt, 'symbolic-ref', '--short', 'HEAD').stdout.trim(), 'tools/x')   // the item's branch, at its commit
  writeFileSync(join(cloud, 'more.txt'), 'more\n')    // pushed again after it was taken: not deleted
  git(cloud, 'add', 'more.txt')
  git(cloud, 'commit', '-q', '-m', 'More')
  git(cloud, 'push', '-q', 'origin', 'cloud/x')
  const later = git(cloud, 'rev-parse', 'HEAD').stdout.trim()
  w.dropCloud('cloud/x', sha)
  assert.equal(w.remoteSha('cloud/x'), later)
  w.dropCloud('cloud/x', later)
  assert.equal(w.remoteSha('cloud/x'), '')
  assert.equal(w.takeCloud('cloud/x', later), false)   // gone: git cannot take it
})

test('a clone whose origin the cloud cannot reach: the copy named personal is used, and claude starts in a clone of it',
  (it) => {
    const { home, repo, wt } = world(it)
    const copy = join(home, 'copy.git')                // the github.com copy (dev/memory personal-github-copy)
    git(home, 'clone', '-q', '--bare', join(home, 'origin.git'), copy)
    git(repo, 'remote', 'add', 'personal', copy)
    const w = cloudWorld({ t: join(home, 'tools'), lane: 'tools' }, repo, wt)
    const bin = join(home, 'bin')
    mkdirSync(bin)
    writeFileSync(join(bin, 'claude'), `#!/bin/bash\ngit remote get-url origin > "${home}/started-from"\necho "${LINK}"\n`)
    chmodSync(join(bin, 'claude'), 0o755)
    const path = process.env.PATH
    process.env.PATH = `${bin}:${path}`
    try {
      assert.deepEqual(w.startCloud('the task'), { link: LINK, why: '' })
      assert.equal(readFileSync(join(home, 'started-from'), 'utf8').trim(), copy)
      assert.deepEqual(w.startCloud('again'), { link: LINK, why: '' })   // the clone kept: brought to the copy's main
    } finally {
      process.env.PATH = path
    }
    const cloud = join(home, 'cloud')                  // the cloud session pushes to the copy, not to origin
    git(home, 'clone', '-q', copy, cloud)
    git(cloud, 'checkout', '-q', '-b', 'cloud/y')
    git(cloud, 'commit', '-q', '--allow-empty', '-m', 'The item')
    git(cloud, 'push', '-q', 'origin', 'cloud/y')
    const sha = git(cloud, 'rev-parse', 'HEAD').stdout.trim()
    assert.equal(w.remoteSha('cloud/y'), sha)
    assert.equal(w.takeCloud('cloud/y', sha), true)
    assert.equal(git(wt, 'rev-parse', 'HEAD').stdout.trim(), sha)
    w.dropCloud('cloud/y', sha)
    assert.equal(w.remoteSha('cloud/y'), '')
  })
