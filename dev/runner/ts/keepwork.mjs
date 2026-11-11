// keep.ts's keepWork, read and written for real: git in a build folder. Used before each build (buildworld.mjs). Stop has a
// Rust twin until part 6 (board-window/src/control/stopworld.rs): change both or neither.
import { fileStamp, git, gitOk, gitOut, isDir } from './world.mjs'

// What <dir> has uncommitted goes on a new branch stopped/<name>-<time> made at its HEAD, its commit's message opening
// with <why>; the folder is left clean for the next build. null: no folder, or nothing to keep
export function keepWork(dir, name, why) {
  if (!isDir(dir)) return null
  git(dir, 'rebase', '--abort')                     // a rebase settled halfway: its commit stays as it was
  if (!gitOut(dir, 'status', '--porcelain')) return null
  const branch = `stopped/${name}-${fileStamp(new Date())}`
  const ok = gitOk(dir, 'add', '-A')                // first: it settles an unmerged path as it is, markers included
    && gitOk(dir, 'checkout', '-q', '-b', branch)
    && gitOk(dir, 'commit', '-q', '--no-verify', '-m', `${why}: what the session left uncommitted`)
  git(dir, 'checkout', '-q', '--detach')
  return { branch, ok }
}
