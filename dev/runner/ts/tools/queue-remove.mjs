// run-queue.sh queue-remove <WORK.md> <title start>...: drops the items whose bold title starts so, from the Bugs, the
// Queue or Waiting for the maintainer, and renumbers that list (runner/ts/queuefile.ts). One not there: "not dropped:
// not found: <title start>" and exit 1, the file as it was. By hand, only while the runner is stopped.
import { readFileSync, writeFileSync } from 'node:fs'
import { NotApplied, remove } from '../queuefile.ts'

export function main(args) {
  if (args.length < 1) {
    console.error('usage: run-queue.sh queue-remove <WORK.md> <title start>...')
    return 2
  }
  const [path, ...starts] = args
  let text
  try {
    text = remove(readFileSync(path, 'utf8'), starts)
  } catch (error) {
    if (!(error instanceof NotApplied)) throw error
    console.error(`not dropped: ${error.message}`)
    return 1
  }
  writeFileSync(path, text)
  return 0
}
