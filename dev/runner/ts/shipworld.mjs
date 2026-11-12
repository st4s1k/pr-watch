// What is left of the shipping's world in node (the ship itself is Rust's: board-window/src/ship/, its world world.rs and
// shipworld.rs there), read and written for real: what a replay with its short session (rebase.ts) and the fix folder (the
// `fix-tree` part) read. Rust starts both (board-window/src/ship/world.rs) and parks, holds the ship lock and marks a ship itself.
// git in ../pr-watch and the fix folder with the merge drivers, rebase-resolve.sh, a Claude session in ../pr-watch. Its
// folders: world.mjs's folders().
import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { runSession } from './sessionworld.mjs'
import { keepWork } from './keepwork.mjs'
import { sleep } from './waitsworld.mjs'
import { fillPrompt, git, gitOk as ok, gitOut as out, isDir, quietGit, sayer } from './world.mjs'

// The merge drivers a replay picks with: CHANGELOG.md and the test ratchet merge by themselves, docs pictures keep
// main's (runner/changelog.attributes); the drivers are Rust's (board-window/src/cmds/mergedrivers.rs). Rust's replay has a
// copy (`drivers` in board-window/src/ship/world.rs): change both or neither
const drivers = (t) => ['-c', `core.attributesFile=${t}/runner/changelog.attributes`,
  '-c', `merge.changelog.driver=${t}/run-queue.sh changelog-merge %O %A %B`, '-c', 'merge.keepmain.driver=true',
  '-c', `merge.ratchet.driver=${t}/run-queue.sh ratchet-merge %O %A %B`]

// The world of rebase.ts's replay, for the runner of <f>
export function shipWorld(f) {
  const say = sayer(f)
  const cl = drivers(f.t)
  // <dir> a clean worktree of ../pr-watch at <sha>; what was left changed there dropped (the runner's own folder)
  const at = (dir, sha) => (isDir(dir)
    ? ok(dir, 'checkout', '-q', '-f', '--detach', sha) && ok(dir, 'reset', '-q', '--hard', sha)
    : ok(f.repo, 'worktree', 'add', '-q', '--detach', dir, sha))
  return {
    fix: f.fix,
    say,
    sleep,
    session: (task, label, opts) => runSession(f, f.repo, fillPrompt(task, f), label, opts),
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
  }
}
