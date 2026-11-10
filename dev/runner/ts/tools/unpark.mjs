// run-queue.sh unpark <app|bugs|tests|tools|refactor> <title> [item file]: a parked item back in its queue, as the board's Unpark
// does it. A pair (<id>.json) of dev/queue/parked/ moves back to its lane through queuedir.mjs (unpark), whatever the
// lane. Another item file: its text goes back through queue-add (its place by the queue rule). Exit 1 with why when it
// cannot.
import { existsSync } from 'node:fs'
import { basename, dirname, sep } from 'node:path'
import * as queuedir from '../queuedir.mjs'
import { hand } from '../rusttool.mjs'
import { queueAdd } from './queue-add.mjs'

export const USAGE = {
  args: `<${queuedir.LANES.join('|')}> <title> [item file]`,
  help: "a parked item back in its queue, as the board's Unpark does it. With an item file: its text goes back through queue-add. Exit 1 with why when it cannot.",
}

const LANES = queuedir.LANES
const WRONG = `usage: run-queue.sh unpark ${USAGE.args}`

const fail = (line) => {
  console.error(line)
  return 1
}

export function main(args) {
  const [lane, title, file] = args
  if (args.length < 2 || args.length > 3 || !LANES.includes(lane)) return fail(WRONG)
  if (lane === 'tools') return hand('queuedir', ['unpark', 'tools', title], dirname(queuedir.ROOT)) === 0 ? 0 : 1
  if (file?.endsWith('.json') && file.startsWith(queuedir.ROOT + sep)) {   // a pair in the queue folder: it moves, any lane
    return hand('queuedir', ['unpark', lane, basename(file, '.json')], dirname(queuedir.ROOT)) === 0 ? 0 : 1
  }
  if (!file || !existsSync(file)) return fail(`unpark: no item file to read: ${file ?? '(none given)'}`)
  return queueAdd([queuedir.slug(title), file, '--force', ...(lane !== 'app' ? ['--lane', lane] : [])])
}
