// run-queue.sh ratchet-merge %O %A %B: git's merge driver for pr-watch's architecture ratchet file (runner/ts/
// mergedrivers.ts says how both sides' counts add up); the result goes to %A
import { readFileSync, writeFileSync } from 'node:fs'
import { pythonJson, ratchetMerge } from '../mergedrivers.ts'

export const USAGE = {
  args: '%O %A %B',
  help: "git's merge driver for pr-watch's architecture ratchet file (runner/ts/mergedrivers.ts says how both sides' counts add up);\n" +
    'the result goes to %A.',
}

export function main([base, ours, theirs]) {
  const [b, o, t] = [base, ours, theirs].map((path) => JSON.parse(readFileSync(path, 'utf8')))
  writeFileSync(ours, pythonJson(ratchetMerge(b, o, t), 2) + '\n')
}
