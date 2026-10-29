// run-queue.sh changelog-merge %O %A %B: git's merge driver for pr-watch's CHANGELOG.md (runner/ts/mergedrivers.ts
// says what it keeps); the result goes to %A
import { readFileSync, writeFileSync } from 'node:fs'
import { changelogMerge } from '../mergedrivers.ts'

export const USAGE = {
  args: '%O %A %B',
  help: "git's merge driver for pr-watch's CHANGELOG.md (runner/ts/mergedrivers.ts says what it keeps); the result goes to %A.",
}

export function main([base, ours, theirs]) {
  const [b, o, t] = [base, ours, theirs].map((path) => readFileSync(path, 'utf8'))
  writeFileSync(ours, changelogMerge(b, o, t))
}
