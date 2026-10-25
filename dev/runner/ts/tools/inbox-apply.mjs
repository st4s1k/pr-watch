// run-queue.sh inbox-apply <WORK.md> <inbox folder> [queue]: puts the inbox in WORK.md, for the runner's apply
// (runner/ts/inbox.ts); with queue, every item in the Queue (the tests runner's tests-work.md, which has no Bugs list).
// First the removals (remove-<name>.txt: its first line, the title start of an item to drop), then the items
// (<NN>-<name>.item, each at its place NN), as runner/ts/queuefile.ts reads them. A file applied stays in the inbox:
// the runner moves it to <inbox>/done/ once its change is on main (2026-10-07: a build cut by the usage limit took five
// changes with it, their files already in done); one that is not moves there at once as <name>.failed.
//
// A removal and an item written within 10 minutes of each other are applied both or neither (2026-10-07 03:26: an item
// failed beside the removal of the item it replaced; the removal went through and the queue lost that item).
//
// Each item lands with the strings of tests/strings.sh put out of it (runner/ts/stringscrub.ts, as queue-add does):
// the commit hook refuses them, and one hand-written item naming a team repo held the whole queue commit for three
// hours (2026-10-19).
//
// An item with no "Queued: <time>" line gets one as it lands: the 3-day jump of the order counts from it.
//
// A removal parks its item as cut before WORK.md loses it (runner/ts/queuedir.mjs cut: dev/queue/parked/<lane>/, the
// `queue` branch), with the time and why: the removal's second line "Why: <why>", else the file's name. Never one that
// is held. A removal with no Why line beside an item of its moment is the old version of that item (a remove+add):
// it leaves outright, one queue.log line, no copy (the maintainer, 2026-10-24: "move all items that we cut to parked").
//
// Prints one line per file: what was applied, for the runner's commit ("dropped <title start>", or the item's title),
// then a tab and the file's name; or why not, for queue.log ("not queued: <file>: <why>", "not dropped: <file>:
// <why>").
import { spawnSync } from 'node:child_process'
import { mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs'
import { basename, dirname, join, resolve } from 'node:path'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { cutListed, saveCuts } from '../queuedir.mjs'
import { blockOf, find, insert, NotApplied, QUEUED, remove, title, unconfirmedWarning } from '../queuefile.ts'
import { said, scrub, stringsPattern } from '../stringscrub.ts'

const MOMENT = 600_000                              // ms: files written this close came from the same moment

const isRemoval = (file) => basename(file).startsWith('remove-')

// A removal's lines: the title start, and why (its "Why: " line, else its file's name; given: it had that line)
function removalOf(file) {
  const lines = readFileSync(file, 'utf8').split(/\r\n|\r|\n/)
  const why = lines.slice(1).find((l) => /^Why:\s*\S/.test(l))?.replace(/^Why:\s*/, '').trim()
  return { start: (lines[0] ?? '').trim(), why: why || `removed through the inbox (${basename(file)})`, given: Boolean(why) }
}

// The Parked lane of an item dropped through <inbox>: the tests' and the tools' own, else by its tag
const laneOfInbox = (inbox) => ({ tests: 'tests', tools: 'tools' })[basename(resolve(inbox))] ?? null

// The repo WORK.md is in: its tests/strings.sh is the one the queue commit's hook runs
function repoOf(path) {
  const ran = spawnSync('git', ['-C', dirname(resolve(path)), 'rev-parse', '--show-toplevel'], { encoding: 'utf8' })
  return ran.status === 0 ? ran.stdout.trim() : dirname(resolve(path))
}

const readText = (path) => {
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}

// The inbox applied to <path>, as the command line has it: what it prints, and its warnings and scrubs on stderr
export function inboxApply(path, inbox, lane = null) {
  const pattern = stringsPattern(readText(join(repoOf(path), 'tests', 'strings.sh')))
  const drop = (text, file) => {
    const { start } = removalOf(file)
    if (!start) throw new NotApplied('its first line is empty: no title to drop')
    return [remove(text, [start]), 'dropped ' + start]
  }
  const put = (text, file) => {
    const pos = basename(file).split('-')[0]
    let [item, count] = scrub(readFileSync(file, 'utf8'), pattern)
    if (count) process.stderr.write(`${basename(file)}: ${said(count)}\n`)   // an item written straight into the inbox
    if (!/^\d+$/.test(pos)) throw new NotApplied('its name does not start with its place (<NN>-<name>.item)')   // (2026-10-19)
    if (!QUEUED.test(item)) item = item.replace(/\n+$/, '') + `\nQueued: ${ymdhm(new Date())}`   // the stamp the 3-day
    return [insert(text, Number(pos), item, lane).text, title(blockOf(item.trim()))]                 // jump counts from
  }
  // (text, {file: what was applied}, {file: why not}): each file not held, the removals first
  const apply = (text, files, held) => {
    const done = new Map()
    const failed = new Map()
    for (const file of files) {
      if (held.has(file)) continue
      try {
        let what
        ;[text, what] = (isRemoval(file) ? drop : put)(text, file)
        done.set(file, what)
      } catch (error) {                             // any other error: this file's, never the whole inbox's
        failed.set(file, error instanceof NotApplied ? error.message : `${error?.name ?? 'Error'}: ${error?.message ?? error}`)
      }
    }
    return [text, done, failed]
  }
  const mtime = (file) => statSync(file).mtimeMs
  const sameMoment = (a, b) => isRemoval(a) !== isRemoval(b) && Math.abs(mtime(a) - mtime(b)) <= MOMENT
  const heldBy = (file) => `held: ${basename(file)} from the same moment was not ${isRemoval(file) ? 'dropped' : 'queued'}`

  let names = []
  try {
    names = readdirSync(inbox)
  } catch {}
  const files = [...names.filter((n) => n.startsWith('remove-') && n.endsWith('.txt')).sort(),
    ...names.filter((n) => n.endsWith('.item')).sort()].map((n) => join(inbox, n))
  const before = readFileSync(path, 'utf8')
  const held = new Map()
  let text, done, failed
  for (;;) {                                        // each hold can make another fail (its old item stays queued) and
    ;[text, done, failed] = apply(before, files, held)   // holds its own partners too
    const more = new Map()
    for (const g of done.keys()) {
      for (const file of [...failed.keys(), ...held.keys()]) if (sameMoment(g, file)) more.set(g, heldBy(file))
    }
    if (!more.size) break
    for (const [g, why] of more) held.set(g, why)
  }
  const cuts = []                                   // each item dropped, cut before WORK.md is written
  for (const file of [...done.keys()].filter(isRemoval)) {
    const { start, why, given } = removalOf(file)
    const rewritten = !given && [...done.keys()].some((g) => !isRemoval(g) && sameMoment(file, g))   // a remove+add
    cutListed(find(before, start), rewritten ? `queued in the same commit (${basename(file)})` : why, laneOfInbox(inbox))
    cuts.push(start)
  }
  if (cuts.length) saveCuts(`cut: ${cuts.join('; ')}`)
  if (text !== before) writeFileSync(path, text)
  mkdirSync(join(inbox, 'done'), { recursive: true })
  for (const file of files) {
    const name = basename(file)
    if (done.has(file)) {
      console.log(`${done.get(file)}\t${name}`)     // left in the inbox until the change is on main
      if (!isRemoval(file)) process.stderr.write(unconfirmedWarning(readFileSync(file, 'utf8')))   // to queue.log
      continue
    }
    console.log(`not ${isRemoval(file) ? 'dropped' : 'queued'}: ${name}: ${failed.get(file) || held.get(file)}`)
    renameSync(file, join(inbox, 'done', name + '.failed'))
  }
}

export function main(args) {
  if (args.length < 2 || args.length > 3) {
    console.error('usage: run-queue.sh inbox-apply <WORK.md> <inbox folder> [queue]')
    return 2
  }
  inboxApply(args[0], args[1], args[2] === 'queue' ? 'queue' : null)
  return 0
}
