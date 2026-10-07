// The shipping's world (runner/ts/ship.ts, syntax.ts, push.ts, release.ts, rebase.ts, park.ts), read and written for
// real: git in ../pr-watch and its worktrees (the fix folder, ../pr-watch-ship, ../pr-watch-release, the park folder)
// with the merge drivers, rebase-resolve.sh, the parsers, park.py, bin/release.sh, the ship lock, a Claude session in
// ../pr-watch. Its folders come from run-queue.sh, as ts passes them (runner/ts.sh).
import { spawnSync } from 'node:child_process'
import { mkdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { hold } from './hold.ts'
import { lockWorld } from './lockworld.mjs'
import { session } from './session.ts'
import { sessionWorld } from './sessionworld.mjs'
import { sleep } from './waitsworld.mjs'
import { git, ownEnv, python, quietGit, runInto, sayer } from './world.mjs'

const PARSE = 'import ast, sys; ast.parse(sys.stdin.read(), sys.argv[1])'

const isDir = (path) => {                            // as bash's [ -d <path> ]
  try {
    return statSync(path).isDirectory()
  } catch {
    return false
  }
}

// The merge drivers a replay and a park pick with: the two runners' WORK.md lists, CHANGELOG.md and the test ratchet
// merge by themselves, docs pictures keep main's (runner/changelog.attributes)
const drivers = (t) => ['-c', `core.attributesFile=${t}/runner/changelog.attributes`,
  '-c', `merge.changelog.driver=${t}/runner/changelog-merge.py %O %A %B`, '-c', 'merge.keepmain.driver=true',
  '-c', `merge.workmd.driver=${t}/runner/workmd-merge.py %O %A %B`,
  '-c', `merge.ratchet.driver=${t}/runner/ratchet-merge.py %O %A %B`]

const ok = (dir, ...args) => git(dir, ...args).status === 0
const out = (dir, ...args) => (git(dir, ...args).stdout ?? '').trim()

// The ShipWorld of runner/ts/ship.ts; <end>: the file the bash side reads the answer from ('': none). A session that
// started (after its waits) writes its answer file's path there, so node failing after does not run it again
export function shipWorld(f, end = '') {
  const ship = join(f.w, 'pr-watch-ship')
  const rel = join(f.w, 'pr-watch-release')
  const park = join(f.w, 'pr-watch-park' + (f.lane ? `-${f.lane}` : ''))
  const lock = join(f.s, '.ship.lock')
  const releaseLog = (version) => join(f.t, 'sessions', `release-${version}.log`)
  const cl = drivers(f.t)
  // <dir> a clean worktree of ../pr-watch at <sha>; what was left changed there dropped (the runner's own folder)
  const at = (dir, sha) => (isDir(dir)
    ? ok(dir, 'checkout', '-q', '-f', '--detach', sha) && ok(dir, 'reset', '-q', '--hard', sha)
    : ok(f.repo, 'worktree', 'add', '-q', '--detach', dir, sha))
  let held = f.held                                  // the lock this node holds, else the one bash handed
  return {
    fix: f.fix,
    dev: f.dev,
    ship,
    park,
    say: sayer(f),
    sleep,
    session: (task, label) => session(sessionWorld({ ...f, held }, f.repo, end), task, label),
    hold: () => {                                    // its holder: this node, so a node that died lets go
      hold(lockWorld(f), lock, String(process.pid))
      held = lock
    },
    letGo: () => {
      rmSync(lock, { recursive: true, force: true })
      held = f.held
    },
    // git in ../pr-watch and its worktrees
    fetch: () => quietGit(f.repo, 'fetch', '-q', 'origin'),
    isAncestor: (a, b) => ok(f.repo, 'merge-base', '--is-ancestor', a, b),
    mergeBase: (a, b) => out(f.repo, 'merge-base', a, b),
    head: (dir) => out(dir, 'rev-parse', 'HEAD'),
    checkout: (dir, sha) => ok(dir, 'checkout', '-q', '--detach', sha),
    fixTree: (sha) => {
      if (isDir(f.fix)) git(f.fix, 'rebase', '--abort')
      return at(f.fix, sha)
    },
    rebase: (dir, sha, onto, from) => (ok(dir, 'checkout', '-q', '--detach', sha)
      && ok(dir, ...cl, 'rebase', '-q', ...(from ? ['--onto', onto, from] : [onto])))
      || spawnSync(join(f.t, 'runner', 'rebase-resolve.sh'), [dir], { stdio: ['ignore', 'inherit', 1] }).status === 0,
    conflicts: (dir) => splitLines(out(dir, 'diff', '--name-only', '--diff-filter=U')),
    abort: (dir) => {
      git(dir, 'rebase', '--abort')
    },
    // the parse check
    changed: (sha) => splitLines(out(f.repo, 'diff', '--name-only', `origin/main...${sha}`)),
    fileAt: (sha, path) => {
      const shown = git(f.repo, 'show', `${sha}:${path}`)
      return shown.status === 0 ? shown.stdout : null
    },
    parse: (parser, path, text) => {
      const ran = parser === 'python' ? spawnSync('/usr/bin/python3', ['-c', PARSE, path], { input: text, encoding: 'utf8' })
        : spawnSync('bash', ['-n'], { input: text, encoding: 'utf8' })
      return { ok: ran.status === 0, said: (ran.stdout ?? '') + (ran.stderr ?? '') }
    },
    syntaxLog: (sha) => join(f.t, 'sessions', `syntax-${sha.slice(0, 7)}.log`),
    write: (path, text) => {
      mkdirSync(dirname(path), { recursive: true })
      writeFileSync(path, text)
    },
    // the push and the release
    shipTree: () => {
      if (!isDir(ship)) git(f.repo, 'worktree', 'add', '-q', '--detach', ship, 'origin/main')
      git(ship, 'rebase', '--abort')
      git(ship, 'reset', '-q', '--hard')
    },
    push: (sha) => quietGit(f.repo, 'push', '-q', 'origin', `${sha}:main`),
    shipped: (sha) => writeFileSync(f.shipped, sha + '\n'),
    mainHead: () => out(f.repo, 'rev-parse', 'origin/main'),
    newestTag: () => newestRelease(out(f.repo, 'tag', '--sort=-v:refname')),
    changelogAt: (sha) => git(f.repo, 'show', `${sha}:CHANGELOG.md`).stdout ?? '',
    releaseLog,
    cut: (version) => {                              // release.sh's tests: only that its head is the one cut (the
      quietGit(rel, 'fetch', '-q', 'origin')        // tests job tests each release)
      if (ok(rel, 'checkout', '-q', '-B', 'release-cut', 'origin/main')) ok(rel, 'branch', '-q', '--set-upstream-to=origin/main')
      const head = out(rel, 'rev-parse', 'HEAD')
      return runInto(releaseLog(version), 'bin/release.sh', [version],
        { cwd: rel, env: ownEnv({ RELEASE_TESTS: `test "$(git rev-parse HEAD)" = ${head}` }) }).status === 0
    },
    // the park
    subject: (sha) => out(f.repo, 'log', '-1', '--format=%s', sha),
    parkTree: () => at(park, 'origin/main'),
    baseCommits: (sha) => splitLines(out(f.repo, 'log', '--reverse', '--format=%H %s', `origin/main..${sha}`))
      .map((l) => ({ sha: l.slice(0, l.indexOf(' ')), subject: l.slice(l.indexOf(' ') + 1) })),
    keep: (sha) => {
      if (ok(park, ...cl, 'cherry-pick', sha)) return true
      if (!out(park, 'status', '--porcelain')) {     // there already
        git(park, 'cherry-pick', '--skip')
        return true
      }
      git(park, 'cherry-pick', '--abort')
      return false
    },
    parkItem: (subject, why, build) => {
      const ran = python(join(f.t, 'runner', 'park.py'), join(park, 'WORK.md'), subject, why, build, join(f.t, 'parked'))
      if (!ran.ok) return null
      const [name = '', slug = ''] = ran.out.split('\t')
      return { name, slug }
    },
    markParked: (slug, sha) => {
      git(f.repo, 'update-ref', `refs/parked/${slug}`, sha)
    },
    commitParked: (name) => ok(park, 'commit', '-qam', `WORK.md: parked ${name}`)
      && quietGit(park, 'push', '-q', 'origin', 'HEAD:main'),
  }
}
