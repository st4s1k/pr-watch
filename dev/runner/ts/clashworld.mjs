// The git a version clash is settled with (runner/ts/versionclash.ts), for real, in the item's worktree: the rebase
// on main, a stopped rebase's files in conflict and their three texts, git's own three-way merge, the rebase gone on
// or given up.
import { spawnSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { git, gitOk, gitOut } from './world.mjs'

// The ClashWorld of the worktree <wt>, its tools in <tools> (<wt>/dev), rebased on <onto>; <say>: a queue.log line
export function clashWorld(wt, tools, onto, say) {
  const conflicts = () => [...new Set(splitLines(gitOut(tools, 'ls-files', '-u', '--', ':/'))   // from the tools
    .map((l) => l.slice(l.indexOf('\t') + 1)))]     // root; pr-watch's own files as ../<path>
  const blob = (text) => spawnSync('git', ['-C', wt, 'hash-object', '-w', '--stdin'], { input: text, encoding: 'utf8' })
    .stdout?.trim() ?? ''
  return {
    rebaseOnMain: () => (gitOk(wt, 'rebase', '-q', onto) ? null : conflicts()),
    stages: (path) => [1, 2, 3].map((n) => git(tools, 'show', `:${n}:./${path}`).stdout ?? ''),
    merge: (base, main, item) => {
      const ran = git(wt, 'merge-file', '-p', '--object-id', blob(main), blob(base), blob(item))
      return ran.status === 0 ? ran.stdout : null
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
