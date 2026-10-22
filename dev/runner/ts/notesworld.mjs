// The clone's own notes go to main by themselves (runner/ts/toolsworld.mjs's takeMain): edits under dev/memory and
// dev/notes (Claude's memory files and the notes, written in the clone by hand) are committed as one plain commit in a
// worktree at main and pushed, so they never keep the clone from taking main (the maintainer, 2026-10-22: "yes"). Only
// those two folders, never another path. A file main changed meanwhile is not overwritten: the edits stay as they
// were, and that is the wait's reason.
import { cpSync, existsSync, mkdirSync, rmSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { git, gitOk, isDir, quietGit } from './world.mjs'

export const NOTES_COMMIT = 'Memory and notes, from the clone'

// The clone's edited or new files under <dirs> (git status --porcelain, from the repo's root)
const edited = (repo, dirs) => splitLines(git(repo, 'status', '--porcelain', '-uall', '--', ...dirs).stdout ?? '')
  .map((l) => ({ path: l.slice(3), fresh: l.startsWith('??') })).filter((e) => e.path)

// <repo>: the clone, <dirs>: its memory and notes folders from the repo's root, <main>: main as last fetched, <tree>: a
// worktree's place for the commit. '' when there was nothing to commit or it is on main; else why it could not
export function notesToMain(repo, dirs, main, tree) {
  const files = edited(repo, dirs)
  if (!files.length) return ''
  const clash = files.find((e) => (e.fresh ? gitOk(repo, 'cat-file', '-e', `${main}:${e.path}`)
    : !gitOk(repo, 'diff', '--quiet', 'HEAD', main, '--', e.path)))
  if (clash) return `your edits to ${clash.path} in the clone clash with main`
  if (isDir(tree)) git(repo, 'worktree', 'remove', '--force', tree)
  mkdirSync(dirname(tree), { recursive: true })
  if (!gitOk(repo, 'worktree', 'add', '-q', '--detach', tree, main)) return 'no worktree for the clone\'s notes'
  try {
    for (const e of files) {
      if (existsSync(join(repo, e.path))) {
        mkdirSync(dirname(join(tree, e.path)), { recursive: true })
        cpSync(join(repo, e.path), join(tree, e.path))
      } else {
        rmSync(join(tree, e.path), { force: true })
      }
    }
    if (!gitOk(tree, 'add', '-A', '--', ...dirs) || !gitOk(tree, 'commit', '-q', '-m', NOTES_COMMIT)) {
      return 'the clone\'s notes could not be committed'
    }
    if (!quietGit(tree, 'push', '-q', 'origin', 'HEAD:main')) return 'the clone\'s notes could not be pushed to main'
  } finally {
    git(repo, 'worktree', 'remove', '--force', tree)
  }
  for (const e of files) {                          // main has them now: the clone's copies make way for the fast-forward
    if (e.fresh) rmSync(join(repo, e.path), { force: true })
    else git(repo, 'checkout', '-q', 'HEAD', '--', e.path)
  }
  return ''
}
