// run-queue.sh unpark <app|bugs|tests|tools> <title> [item file]: a parked item back in its queue, as the board's Unpark
// does it. A pair (<id>.json) of dev/queue/parked/ moves back to its lane through queuedir.mjs (unpark), whatever the
// lane. Another item file: its text goes back through queue-add (its place by the queue rule). Exit 1 with why when it
// cannot.
import { existsSync } from 'node:fs'
import { basename, sep } from 'node:path'
import * as queuedir from '../queuedir.mjs'
import { queueAdd } from './queue-add.mjs'

const LANES = ['app', 'bugs', 'tests', 'tools']
const USAGE = `usage: run-queue.sh unpark <${LANES.join('|')}> <title> [item file]`

const fail = (line) => {
  console.error(line)
  return 1
}

export function main(args) {
  const [lane, title, file] = args
  if (args.length < 2 || args.length > 3 || !LANES.includes(lane)) return fail(USAGE)
  if (lane === 'tools') return queuedir.run(['unpark', 'tools', title]) ? 0 : 1
  if (file?.endsWith('.json') && file.startsWith(queuedir.ROOT + sep)) {   // a pair in the queue folder: it moves, any lane
    return queuedir.run(['unpark', lane, basename(file, '.json')]) ? 0 : 1
  }
  if (!file || !existsSync(file)) return fail(`unpark: no item file to read: ${file ?? '(none given)'}`)
  return queueAdd([queuedir.slug(title), file, '--force', ...(lane === 'tests' || lane === 'bugs' ? ['--lane', lane] : [])])
}
