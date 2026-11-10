// A made-up clone for the tests of unpark and the parks (runner/ts/tools/): tests/strings.sh, committed; its build folder
// work/dev a clone of it; its tools root clone/dev with state/queue.log. Nothing real is read or written.
import { spawnSync } from 'node:child_process'
import { mkdirSync, realpathSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { git, standIn } from './queuekit.mjs'
import { tempDir } from './tempdir.mjs'

export const STRINGS = 'git grep $mode -n -i -E "s[g]irlea|n[x]t-api|(^|[^0-9])5[0]1([^0-9]|$)" -- . && exit 1\n'

export function clone(it) {
  const tmp = realpathSync(tempDir(it, 'queueadd'))
  const repo = join(tmp, 'clone')
  const tools = join(repo, 'dev')
  mkdirSync(join(tools, 'state'), { recursive: true })
  mkdirSync(join(repo, 'tests'))
  writeFileSync(join(repo, 'tests', 'strings.sh'), STRINGS)
  writeFileSync(join(repo, '.gitignore'), 'dev/state/\ndev/inbox/\n')
  writeFileSync(join(tools, 'state', 'queue.log'), '')
  git(repo, 'init', '-q', '-b', 'main')
  git(repo, 'add', '-A')
  git(repo, 'commit', '-q', '-m', 'start')
  const work = join(tmp, 'work')
  mkdirSync(work)
  spawnSync('git', ['clone', '-q', repo, join(work, 'dev')])
  standIn(tools)
  return { tmp, repo, tools, work }
}
