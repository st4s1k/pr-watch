// What is left of the shipping's world in node (the ship itself is Rust's: board-window/src/ship/, its world world.rs and
// shipworld.rs there), read and written for real: what the build loop's park and retry (park.ts), a replay with its short
// session (rebase.ts) and the fix folder (the `fix-tree` part) read. git in ../pr-watch and its worktrees (the fix folder, the
// park folder) with the merge drivers, rebase-resolve.sh, the ship lock, a Claude session in ../pr-watch. Its folders:
// world.mjs's folders().
import { spawnSync } from 'node:child_process'
import { rmSync } from 'node:fs'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { laneBy } from '../../devboard/hooks/reader/lanetable.ts'
import { hold } from './hold.ts'
import { setLaneMark } from './lanestate.mjs'
import { lockWorld } from './lockworld.mjs'
import { session } from './session.ts'
import { sessionWorld } from './sessionworld.mjs'
import { keepWork } from './keepwork.mjs'
import { slugOf } from './names.ts'
import * as queuedir from './queuedir.mjs'
import { sleep } from './waitsworld.mjs'
import { fillPrompt, git, gitOk as ok, gitOut as out, isDir, quietGit, sayer, toolLogged } from './world.mjs'

// The merge drivers a replay picks with: CHANGELOG.md and the test ratchet merge by themselves, docs pictures keep
// main's (runner/changelog.attributes); the drivers are Rust's (board-window/src/cmds/mergedrivers.rs). Rust's replay has a
// copy (`drivers` in board-window/src/ship/world.rs): change both or neither
const drivers = (t) => ['-c', `core.attributesFile=${t}/runner/changelog.attributes`,
  '-c', `merge.changelog.driver=${t}/run-queue.sh changelog-merge %O %A %B`, '-c', 'merge.keepmain.driver=true',
  '-c', `merge.ratchet.driver=${t}/run-queue.sh ratchet-merge %O %A %B`]

// The world of park.ts's park and retryAlone and of rebase.ts's replay, for the runner of <f>
export function shipWorld(f) {
  const fl = laneBy('env', f.lane)?.folder || 'app'
  const park = f.work('park' + (f.lane ? `-${f.lane}` : ''))
  const lock = join(f.s, '.ship.lock')
  const say = sayer(f)
  const cl = drivers(f.t)
  // <dir> a clean worktree of ../pr-watch at <sha>; what was left changed there dropped (the runner's own folder)
  const at = (dir, sha) => (isDir(dir)
    ? ok(dir, 'checkout', '-q', '-f', '--detach', sha) && ok(dir, 'reset', '-q', '--hard', sha)
    : ok(f.repo, 'worktree', 'add', '-q', '--detach', dir, sha))
  let held = f.held                                  // the lock this node holds, else its caller's (HELD)
  return {
    fix: f.fix,
    park,
    say,
    sleep,
    session: (task, label, opts) => session(sessionWorld({ ...f, held }, f.repo, ''), fillPrompt(task, f), label, opts),
    hold: (step) => {                                // its holder: this node, so a node that died lets go
      hold(lockWorld(f), lock, String(process.pid), { who: f.who, ...step })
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
    resolve: (ref) => out(f.repo, 'rev-parse', ref),
    head: (dir) => out(dir, 'rev-parse', 'HEAD'),
    checkout: (dir, sha) => ok(dir, 'checkout', '-q', '--detach', sha),
    fixTree: (sha) => {
      // a doctor may be working here (2026-10-29): what is uncommitted goes on a stopped/ branch, not wiped
      const kept = keepWork(f.fix, 'fix', 'Left in the fix folder')
      if (kept) say(`kept what the fix folder had uncommitted: branch ${kept.branch}`)
      return at(f.fix, sha) && ok(f.fix, 'clean', '-fdq')   // no file a session left
    },
    rebase: (dir, sha, onto, from) => (ok(dir, 'checkout', '-q', '--detach', sha)
      && ok(dir, ...cl, 'rebase', '-q', ...(from ? ['--onto', onto, from] : [onto])))
      || spawnSync(join(f.t, 'runner', 'rebase-resolve.sh'), [dir], { stdio: ['ignore', 'inherit', 1] }).status === 0,
    conflicts: (dir) => splitLines(out(dir, 'diff', '--name-only', '--diff-filter=U')),
    abort: (dir) => {
      git(dir, 'rebase', '--abort')
    },
    shipped: (sha) => setLaneMark(f.s, f.marks, 'shipped', sha + '\n'),
    mainHead: () => out(f.repo, 'rev-parse', 'origin/main'),
    // the park
    subject: (sha) => out(f.repo, 'log', '-1', '--format=%s', sha),
    markParked: (slug, sha) => {
      git(f.repo, 'update-ref', `refs/parked/${slug}`, sha)
    },
    queueRetry: (title, why) => {
      const name = queuedir.find(fl, title)
      return !!name && toolLogged(f.log, 'queuedir', 'retry', fl, name, why).ok
    },
    queueParked: (names, why, build) => {
      const name = names.map((n) => queuedir.find(fl, n)).find(Boolean)
      if (!name) return null
      const itemTitle = queuedir.titleIn(fl, name)
      const slug = slugOf(itemTitle)
      const note = build !== '-' ? `${why}; its build is refs/parked/${slug} (${build})` : why
      return toolLogged(f.log, 'queuedir', 'park', fl, name, note).ok ? { name: itemTitle, slug } : null
    },
  }
}
