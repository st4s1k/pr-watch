// The git a version clash is settled with (runner/ts/versionclash.ts), for real, in the item's worktree: the rebase
// on main, a stopped rebase's files in conflict and their three texts, git's own three-way merge, the rebase gone on
// or given up.
import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { git, gitOk, gitOut } from './world.mjs'

// The ClashWorld of the worktree <wt>, its tools in <tools> (<wt>/dev), rebased on <onto>; <say>: a queue.log line
export function clashWorld(wt, tools, onto, say) {
  const conflicts = () => [...new Set(splitLines(gitOut(tools, 'ls-files', '-u', '--', ':/'))   // from the tools
    .map((l) => l.slice(l.indexOf('\t') + 1)))]     // root; pr-watch's own files as ../<path>
  return {
    rebaseOnMain: () => (gitOk(wt, 'rebase', '-q', onto) ? null : conflicts()),
    stages: (path) => [1, 2, 3].map((n) => git(tools, 'show', `:${n}:./${path}`).stdout ?? ''),
    merge: (base, main, item) => {          // three temp files: git before 2.43 has no merge-file --object-id
      const dir = mkdtempSync(join(tmpdir(), 'clash-'))
      try {
        const files = [main, base, item].map((text, i) => {
          writeFileSync(join(dir, String(i)), text)
          return join(dir, String(i))
        })
        const ran = git(wt, 'merge-file', '-p', ...files)
        return ran.status === 0 ? ran.stdout : null
      } finally {
        rmSync(dir, { recursive: true, force: true })
      }
    },
    settle: (path, text) => {
      writeFileSync(join(tools, path), text)
      const on = gitOk(tools, 'add', '--', path) && spawnSync('git', ['-C', wt, 'rebase', '--continue'],
        { stdio: 'ignore', env: { ...process.env, GIT_EDITOR: 'true' } }).status === 0   // the commit's own message
      return on ? null : conflicts()
    },
    giveUp: () => {
      git(wt, 'rebase', '--abort')
    },
    say,
  }
}
