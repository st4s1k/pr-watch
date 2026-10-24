// A made-up clone for the tests of queue-add and unpark (runner/ts/tools/): WORK.md with an empty Queue and Bugs,
// dev/tests-work.md, tests/strings.sh, committed; its build folder work/dev a clone of it; its tools root clone/dev with
// state/queue.log. Nothing real is read or written.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, realpathSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { envOf, git } from './queuekit.mjs'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
export const STRINGS = 'git grep $mode -n -i -E "s[g]irlea|n[x]t-api|(^|[^0-9])5[0]1([^0-9]|$)" -- . && exit 1\n'

export function clone(it) {
  const tmp = realpathSync(tempDir(it, 'queueadd'))
  const repo = join(tmp, 'clone')
  const tools = join(repo, 'dev')
  mkdirSync(join(tools, 'state'), { recursive: true })
  mkdirSync(join(repo, 'tests'))
  writeFileSync(join(repo, 'WORK.md'), '## Queue (in order)\n\n## Bugs (in order)\n\n')
  writeFileSync(join(tools, 'tests-work.md'), '# Tests\n\n## Queue (in order)\n\n')
  writeFileSync(join(repo, 'tests', 'strings.sh'), STRINGS)
  writeFileSync(join(repo, '.gitignore'), 'dev/state/\ndev/inbox/\n')
  writeFileSync(join(tools, 'state', 'queue.log'), '')
  git(repo, 'init', '-q', '-b', 'main')
  git(repo, 'add', '-A')
  git(repo, 'commit', '-q', '-m', 'start')
  const work = join(tmp, 'work')
  mkdirSync(work)
  spawnSync('git', ['clone', '-q', repo, join(work, 'dev')])
  const k = {
    tmp, repo, tools, work,
    add: (name, text, ...flags) => {
      const src = join(tmp, 'item.txt')
      writeFileSync(src, text)
      return spawnSync(process.execPath, ['--no-warnings', CLI, 'queue-add', name, src, ...flags],
        { encoding: 'utf8', env: envOf(tools, { PR_WATCH_WORK: work }) })
    },
    files: (...inbox) => {
      const where = join(tools, 'inbox', ...inbox)
      return existsSync(where) ? readdirSync(where).filter((n) => n.endsWith('.item')).sort() : []
    },
  }
  return k
}
