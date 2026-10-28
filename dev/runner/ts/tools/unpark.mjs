// run-queue.sh unpark <app|bugs|tests|tools> <title> [item file]: a parked item back in its queue, as the board's Unpark
// does it. Tools: the file moves from dev/queue/parked/tools/ to dev/queue/tools/ (queuedir.mjs unpark). The others: the
// item's text, from [item file], goes back through queue-add (its place by the queue rule: the lists are kept in that
// order) and a removal takes its entry out of WORK.md's Waiting for the maintainer: in the inbox of the runner that
// applies the item (a bug: the bug runner's, so its apply sees the entry and the item in one list; the others: the main
// inbox, the tests' item being in a file of its own). The removal names the title whole, full stop and all, so a longer
// title that starts the same is never taken. A pair (<id>.json) of dev/queue/parked/ goes back to its lane through queuedir,
// whatever the lane: it has no Waiting entry, so no removal. Exit 1 with why when it cannot.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { basename, join, sep } from 'node:path'
import * as queuedir from '../queuedir.mjs'
import { titleOf } from '../queuedir.ts'
import { folders } from '../world.mjs'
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
  const name = queuedir.slug(title)
  const inbox = join(folders().t, 'inbox', lane === 'bugs' ? 'bugs' : '')
  const text = readFileSync(file, 'utf8')
  const added = queueAdd([name, file, '--force', ...(lane === 'tests' || lane === 'bugs' ? ['--lane', lane] : [])])
  if (added) return added
  mkdirSync(inbox, { recursive: true })
  writeFileSync(join(inbox, `remove-${name}.txt`), `${titleOf(text) || title}\nWhy: unparked by you\n`)
  return 0
}
