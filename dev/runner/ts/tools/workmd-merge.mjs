// run-queue.sh workmd-merge %O %A %B: git's merge driver for WORK.md (runner/ts/workmdmerge.ts says how it merges;
// shipworld.mjs names it). The result goes to %A; a clash goes to git merge-file on the whole file, as without this
// driver: exit 1 on a conflict, else 0
import { spawnSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import { mergeWork } from '../workmdmerge.ts'

export function main([basePath, oursPath, theirsPath]) {
  const [base, ours, theirs] = [basePath, oursPath, theirsPath].map((p) => readFileSync(p, 'utf8'))
  const merged = mergeWork(base, ours, theirs)
  if (merged === null) {
    const git = spawnSync('git', ['merge-file', oursPath, basePath, theirsPath], { stdio: 'inherit' })
    return git.status === 0 ? 0 : 1
  }
  writeFileSync(oursPath, merged)
  return 0
}
