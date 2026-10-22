// run-queue.sh queue-insert <WORK.md> <position> <item file>: puts one item (its text without the number, lines after
// the first indented by 3 spaces) at <position> in its list and renumbers it: the Bugs for an item tagged
// *(<size> · bug)* (the list is made when WORK.md has none), else the Queue (runner/ts/queuefile.ts). One that cannot be
// queued: "not queued: <why>" and exit 1. By hand, only while the runner is stopped (it applies its inbox the same way).
import { readFileSync, writeFileSync } from 'node:fs'
import { insert, NotApplied, title, unconfirmedWarning } from '../queuefile.ts'

export function main(args) {
  if (args.length !== 3 || !/^-?\d+$/.test(args[1])) {
    console.error('usage: run-queue.sh queue-insert <WORK.md> <position> <item file>')
    return 2
  }
  const [path, position, file] = args
  const item = readFileSync(file, 'utf8')
  process.stderr.write(unconfirmedWarning(item))
  let done
  try {
    done = insert(readFileSync(path, 'utf8'), Number(position), item)
  } catch (error) {
    if (!(error instanceof NotApplied)) throw error
    console.error(`not queued: ${error.message}`)
    return 1
  }
  writeFileSync(path, done.text)
  for (const b of done.items) console.log(`${done.lane} ${title(b)}`)
  return 0
}
