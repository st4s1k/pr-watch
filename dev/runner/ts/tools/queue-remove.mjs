// run-queue.sh queue-remove <WORK.md> <title start>...: drops the items whose bold title starts so, from the Bugs, the
// Queue or Waiting for the maintainer, and renumbers that list (runner/ts/queuefile.ts). One not there: "not dropped:
// not found: <title start>" and exit 1, the file as it was. Each item dropped is archived first (queuedir.mjs:
// dev/queue/archive/<lane>/, never deleted outright). By hand, only while the runner is stopped.
import { readFileSync, writeFileSync } from 'node:fs'
import { archiveListed, saveArchive } from '../queuedir.mjs'
import { find, NotApplied, remove } from '../queuefile.ts'

export function main(args) {
  if (args.length < 1) {
    console.error('usage: run-queue.sh queue-remove <WORK.md> <title start>...')
    return 2
  }
  const [path, ...starts] = args
  const before = readFileSync(path, 'utf8')
  let text
  try {
    text = remove(before, starts)
  } catch (error) {
    if (!(error instanceof NotApplied)) throw error
    console.error(`not dropped: ${error.message}`)
    return 1
  }
  for (const start of starts) archiveListed(find(before, start), 'removed by hand (queue-remove)')
  saveArchive(`archived: ${starts.join('; ')}`)
  writeFileSync(path, text)
  return 0
}
