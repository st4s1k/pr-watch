// run-queue.sh queue-add <name> <item file> [--dry-run] [--force] [--lane app|bugs|tools|tests|rust]: puts a new queue item
// in its queue folder at the place the queue rule gives it: a pair dev/queue/<lane>/<id>.json + dev/queue/items/<id>.md,
// written by code (runner/ts/queuedir.mjs: committed and pushed on the `queue` branch, main never moves). It needs the
// size tag, gets a Queued: line, and an item with its title already there is refused. With no --lane the item's own
// kind says: a bug goes to bugs, the rest to app. --lane tests: the tests runner's queue, for a failing test.
// --lane rust: the Rust lane's queue (one piece of PR Watch moving into `prw`). Another lane is refused (exit 2).
// While dev/queue/rust/ holds an item, a tools or app item with neither a "Speeds:" nor a "Placed: last" line is refused.
//
// An item is about 10 lines: what you'll see first, then the smallest build; an XL is split into parts, each its own
// item (the maintainer, 2026-10-22).
//
// The item file holds the item's text, no number (bold title first, then "*(<size> · <kind>)*", the maintainer's
// words, Spec: ...); one the runner could not read is refused with why. The place is counted on the folder as the runner
// will see it: the order is the one of every list (devboard/hooks/reader/order.ts; Pinned items, then the rule: by turns
// over size, S S S M M L, from the list's saved turn; Placed last at the bottom). Prints the place and its neighbours.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { isRefused } from '../../../devboard/hooks/reader/item.ts'
import { keyed, laneBy } from '../../../devboard/hooks/reader/lanetable.ts'
import { order, pin, queued, rank } from '../../../devboard/hooks/reader/order.ts'
import { place } from '../groomsort.ts'
import { pyRepr } from '../pyform.ts'
import { NOUN, placeLine, title, withRecord } from '../queueadd.ts'
import * as queuedir from '../queuedir.mjs'
import { noDots, titleOf } from '../queuedir.ts'
import { cut, laneOf, unbulleted, unconfirmed, unreadable } from '../queuefile.ts'
import { said, scrub, stringsPattern } from '../stringscrub.ts'
import { folders } from '../world.mjs'
import { turns } from './groom.mjs'

export const USAGE = {
  args: '<name> <item file> [--dry-run] [--force] [--lane app|bugs|tools|tests|rust]',
  help: 'a new queue item put in its queue folder at the place the queue rule gives it (committed and pushed on the queue branch). It needs\n' +
    'the size tag, gets a Queued line; an item with its title already there is refused. No --lane: a bug goes to bugs, the rest to app.\n' +
    'While the Rust lane holds an item, a tools or app item needs a "Speeds:" or a "Placed: last" line (--force skips it).',
}

const f = folders()

const WRONG = `usage: run-queue.sh queue-add ${USAGE.args}`

const readText = (path) => {
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}

// DECISIONS "A flaky test is a bug", 2026-10-05: until both of these are on main, a new flaky test is only named in
// flaky.log, not queued (the maintainer: "if it is a perpetual loop of spawning bugs, what's the point", then "yes do
// all three"). Parked while either title is in a queue folder or the inbox.
const PARK_UNTIL = ['Tests never write a file a running app reads in place', 'The test suite sets up once per class']

function flakesParked() {
  const texts = []
  for (const dir of [join(f.t, 'inbox'), join(f.t, 'inbox', 'bugs'), join(f.t, 'inbox', 'tests'),
    join(f.t, 'queue', 'app'), join(f.t, 'queue', 'bugs')]) {
    texts.push(...queuedir.itemsIn(dir).map((i) => i.text))     // the .item files and the pairs
  }
  return PARK_UNTIL.some((t) => texts.some((x) => x.includes('**' + t)))
}

// (args without --lane and its value, the lane named or ''); a lane that is none of the five: null (said, exit 2)
function laneFlag(args) {
  const i = args.indexOf('--lane')
  if (i < 0) return [args, '']
  const lane = args[i + 1] ?? ''
  if (!queuedir.LANES.includes(lane)) {
    console.error(`queue-add: --lane ${pyRepr(lane)} is none of ${queuedir.LANES.join(', ')}`)
    return null
  }
  return [[...args.slice(0, i), ...args.slice(i + 2)], lane]
}

// An item as a file in dev/queue/<lane>/: its Queued: line written, its place counted on the files as the runner will
// read them (the saved turn), committed and pushed on the `queue` branch; the place printed. Exit status
const stateOf = (lane) => laneBy('folder', lane)?.state ?? lane      // the lane's name in queue-turns.json and NOUN (lanetable.ts)
function addFolder(lane, name, text, dry) {
  if (queued(text) === null) text += `\nQueued: ${ymdhm(new Date())}`
  if (!queuedir.ensure()) return fail('not queued: the queue folder dev/queue is not there (see queue.log)')
  const found = queuedir.items(lane)
  const want = noDots(title(text))
  const same = found.find((i) => noDots(titleOf(i.text)) === want)
  if (same) return fail(`not queued: already queued as ${same.name}`)
  const turn = Number(keyed(turns(), stateOf(lane)) ?? 0) || 0
  const sorted = order(found.map((i) => i.text.split('\n')), turn)
  const [spot, items] = place(sorted.map((i) => found[i].text.trim()), text, turn)
  console.log(placeLine(NOUN[stateOf(lane)] ?? '', spot, items))
  if (dry) return 0
  const got = queuedir.locked(() => {
    const id = queuedir.add(lane, name, text)
    if (!isRefused(id)) queuedir.save(`added: ${title(text)}`)
    return id
  })
  if (isRefused(got)) return fail(`not queued: ${got.refused}`)
  console.log(`wrote ${join('dev', 'queue', lane, got + '.json')}`)
  return 0
}

const fail = (line) => {
  console.error(line)
  return 1
}

// DECISIONS 2026-11-03 22:30: no comfort work until the port works as before. A tools or app item says it speeds the
// port up ("Speeds:") or waits in later/ ("Placed: last"). The check ends by itself once dev/queue/rust/ is empty.
const comfort = (to, text) => (to === 'tools' || to === 'app') && !/^\s*Speeds:/m.test(text) &&
  pin(text.split('\n'))[0] !== 'last' && queuedir.items('rust').length > 0

// The whole add, as the command line has it: its exit status
export function queueAdd(argv) {
  const flagged = laneFlag(argv)
  if (!flagged) return 2
  const [rest, lane] = flagged
  const dry = argv.includes('--dry-run')
  const args = rest.filter((a) => a !== '--dry-run' && a !== '--force')
  if (args.length !== 2) return fail(WRONG)
  const name = args[0]
  let text = unbulleted(readFileSync(args[1], 'utf8').trim())   // a "- " before the bold title is dropped
  const why = unreadable(text)                      // read as the runner's apply will read it (2026-10-07)
  if (why) return fail(`not queued: ${why}`)
  const [scrubbed, count] = scrub(withRecord(name, text), stringsPattern(readText(join(f.repo, 'tests', 'strings.sh'))))
  text = scrubbed
  if (count) console.log(said(count))
  if (unconfirmed(text) && !argv.includes('--force')) {
    return fail('not queued: a visible or behavioural item needs the maintainer\'s yes first: show a mockup or three ' +
      'lines of what they will see, then add a line Confirmed: "<their words>" (memory: queuing; --force ' +
      'for a fix with no choice in it)')
  }
  const to = lane || (laneOf(text) === 'bugs' ? 'bugs' : 'app')
  if (!argv.includes('--force') && comfort(to, text)) {
    return fail('not queued: comfort waits in dev/queue/later/ until the port is done, so add "Placed: last"; a speed item ' +
      'adds "Speeds: <what it speeds up for the port>" (--force for a runner\'s own add)')
  }
  if (name.startsWith('flaky-') && flakesParked()) {
    console.log('parked: named in flaky.log, not queued, until the in-place writes item and the suite\'s set-up item are on main')
    return 0
  }
  if (rank(text) === null) return fail(`no *(size · kind)* tag in: ${cut(text, 80)}`)
  return addFolder(to, name, text, dry)
}

export const main = (args) => queueAdd(args)
