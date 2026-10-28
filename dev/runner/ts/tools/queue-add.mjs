// run-queue.sh queue-add <name> <item file> [--dry-run] [--force] [--lane app|bugs|tools|tests]: puts a new queue item
// in its queue at the place the queue rule gives it. --lane tools: the dev tools' queue, a pair in dev/queue/tools/
// (<id>.json + dev/queue/items/<id>.md, written by code; runner/ts/queuedir.mjs: committed and pushed on the `queue` branch, main never moves), for an item of the runners,
// the board or the usage code; it needs the size tag, gets a Queued: line, and an item with its title already there is
// refused. --lane tests: the tests runner's queue (inbox/tests/, dev/tests-work.md), for a failing test. Another lane
// is refused (exit 2). The app's lanes still use the inbox until the queue folder takes them (work.md: the queue is a
// folder of item files).
//
// An item is about 10 lines: what you'll see first, then the smallest build; an XL is split into parts, each its own
// item (the maintainer, 2026-10-22).
//
// The item file holds the item's text as in WORK.md, no number (bold title first, then "*(<size> · <kind>)*", the
// maintainer's words, Spec: ...); one the runner's apply could not read is refused with why. The place is counted on
// the queue as the runner will see it at its next look: WORK.md of the build in progress (../pr-watch-work/dev), without
// the item being built, with the inbox's pending removals and items applied. The order is the one of every list
// (devboard/hooks/reader/order.ts), the one the runner keeps the list in (Pinned items, then the rule: by turns over
// size, S S S M M L, from the list's saved turn; Placed last at the bottom). A fold by remove+add keeps the oldest
// part's Queued: line. Writes inbox/<NN>-<name>.item and prints the place and its neighbours.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { isRefused } from '../../../devboard/hooks/reader/item.ts'
import { order, queued, rank } from '../../../devboard/hooks/reader/order.ts'
import { place } from '../groomsort.ts'
import { pyRepr } from '../pyform.ts'
import { building, NOUN, pending, placeLine, TESTS, title, withRecord } from '../queueadd.ts'
import * as queuedir from '../queuedir.mjs'
import { titleOf } from '../queuedir.ts'
import { cut, ensureBugs, laneOf, MARK, read, unbulleted, unconfirmed, unreadable } from '../queuefile.ts'
import { said, scrub, stringsPattern } from '../stringscrub.ts'
import { folders } from '../world.mjs'
import { turns } from './groom.mjs'

const f = folders()

const USAGE = 'usage: run-queue.sh queue-add <name> <item file> [--dry-run] [--force] [--lane app|bugs|tools|tests]'

const readText = (path) => {
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}

const isDir = (path) => {
  try {
    return statSync(path).isDirectory()
  } catch {
    return false
  }
}

const show = (folder, what) => spawnSync('git', ['-C', folder, 'show', what], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })

// The names in <folder> that match, sorted ([] without the folder)
const named = (folder, match) => {
  try {
    return readdirSync(folder).filter(match).sort()
  } catch {
    return []
  }
}

// (the build folder whose queue file counts, the inbox folder, the queue.log prefix of that lane's lines)
function lanePaths(lane) {
  if (lane === 'bugs' || lane === TESTS) {
    const dev = f.work(lane)
    return [isDir(dev) ? dev : f.work('dev'), join(f.t, 'inbox', lane === 'bugs' ? 'bugs' : 'tests'), `[${lane}] `]
  }
  return [f.work('dev'), join(f.t, 'inbox'), '']
}

// The lane's list in its file at the build folder's HEAD (the Bugs, the Queue; the tests runner's own file has its
// Queue only, none yet: empty)
function listed(dev, lane) {
  if (lane === TESTS) {
    const shown = show(dev, 'HEAD:dev/tests-work.md').stdout ?? ''
    return shown.includes(MARK.queue) ? read(shown, 'queue').items : []
  }
  const ran = show(dev, 'HEAD:WORK.md')
  if (ran.status !== 0) throw new Error(`git show HEAD:WORK.md failed in ${dev}: ${(ran.stderr ?? '').trim()}`)
  return read(ensureBugs(ran.stdout), lane).items
}

// The lane's list as the runner will see it at its next look (the Bugs or the Queue)
function queue(lane) {
  const [dev, inbox, prefix] = lanePaths(lane)
  const items = listed(dev, lane).map((b) => b.join('\n').trim().replace(/^\d+\. /, ''))
  const removals = named(inbox, (n) => n.startsWith('remove-') && n.endsWith('.txt'))
    .map((n) => readText(join(inbox, n)).split('\n')[0].trim())
  const adds = named(inbox, (n) => n.endsWith('.item')).filter((n) => /^\d+-/.test(n))
    .map((n) => [Number(n.split('-')[0]), readText(join(inbox, n)).trim()])
  return pending(items, building(readText(f.log).split('\n'), prefix), removals, adds)
}

// DECISIONS "A flaky test is a bug", 2026-10-05: until both of these are on main, a new flaky test is only named in
// flaky.log, not queued (the maintainer: "if it is a perpetual loop of spawning bugs, what's the point", then "yes do
// all three"). Parked while either title is in the build's WORK.md, main's, or the inbox.
const PARK_UNTIL = ['Tests never write a file a running app reads in place', 'The test suite sets up once per class']

function flakesParked() {
  const texts = [show(f.work('dev'), 'HEAD:WORK.md').stdout ?? '', show(f.repo, 'origin/main:WORK.md').stdout ?? '']
  for (const dir of [join(f.t, 'inbox'), join(f.t, 'inbox', 'bugs'), join(f.t, 'inbox', 'tests'),
    join(f.t, 'queue', 'app'), join(f.t, 'queue', 'bugs')]) {
    texts.push(...queuedir.itemsIn(dir).map((i) => i.text))     // the .item files and the pairs
  }
  return PARK_UNTIL.some((t) => texts.some((x) => x.includes('**' + t)))
}

// (args without --lane and its value, the lane named or ''); a lane that is none of the four: null (said, exit 2)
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
const TURN_KEY = { app: 'queue', bugs: 'bugs', tools: 'tools', tests: 'testfix' }
const NOUN_KEY = { app: 'queue', bugs: 'bugs', tools: 'tools', tests: TESTS }
function addFolder(lane, name, text, dry) {
  if (queued(text) === null) text += `\nQueued: ${ymdhm(new Date())}`
  if (!queuedir.ensure()) return fail('not queued: the queue folder dev/queue is not there (see queue.log)')
  const found = queuedir.items(lane)
  const want = title(text).replace(/\.+$/, '')
  const same = found.find((i) => titleOf(i.text).replace(/\.+$/, '') === want)
  if (same) return fail(`not queued: already queued as ${same.name}`)
  const turn = Number(turns()[TURN_KEY[lane] ?? 'queue'] ?? 0) || 0
  const sorted = order(found.map((i) => i.text.split('\n')), turn)
  const [spot, items] = place(sorted.map((i) => found[i].text.trim()), text, turn)
  console.log(placeLine(NOUN[NOUN_KEY[lane] ?? 'queue'] ?? '', spot, items))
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

// The whole add, as the command line has it: its exit status
export function queueAdd(argv) {
  const flagged = laneFlag(argv)
  if (!flagged) return 2
  const [rest, lane] = flagged
  const dry = argv.includes('--dry-run')
  const args = rest.filter((a) => a !== '--dry-run' && a !== '--force')
  if (args.length !== 2) return fail(USAGE)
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
  if (name.startsWith('flaky-') && flakesParked()) {
    console.log('parked: named in flaky.log, not queued, until the in-place writes item and the suite\'s set-up item are on main')
    return 0
  }
  if (rank(text) === null) return fail(`no *(size · kind)* tag in: ${cut(text, 80)}`)
  const target = lane === 'tools' ? 'tools' : lane === 'tests' ? 'tests' : lane === 'bugs' ? 'bugs'
    : lane === 'app' ? 'app' : laneOf(text) === 'bugs' ? 'bugs' : 'app'
  if (target === 'tools' || existsSync(join(queuedir.ROOT, `migrated-${target}.txt`)) || existsSync(join(queuedir.ROOT, target))) {
    return addFolder(target, name, text, dry)
  }
  const list = lane === 'tests' ? TESTS : laneOf(text)
  const inbox = lanePaths(list)[1]
  const [spot, items] = place(queue(list), text, Number(turns()[list] ?? 0) || 0)   // the list as the runner keeps it,
  console.log(placeLine(NOUN[list] ?? '', spot, items))                                // from its turn
  if (dry) return 0
  // pending items at or after this place move one down, so the runner (it applies them in file-name order, each at
  // its number) puts them where they were counted
  mkdirSync(inbox, { recursive: true })
  for (const n of named(inbox, (x) => x.endsWith('.item')).reverse()) {
    const [pos, ...more] = n.split('-')
    if (Number(pos) >= spot) renameSync(join(inbox, n), join(inbox, `${String(Number(pos) + 1).padStart(2, '0')}-${more.join('-')}`))
  }
  const out = join(inbox, `${String(spot).padStart(2, '0')}-${name}.item`)
  writeFileSync(out, text + '\n')
  console.log(`wrote ${out}`)
  return 0
}

export const main = (args) => queueAdd(args)
