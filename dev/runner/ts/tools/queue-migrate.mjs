// run-queue.sh queue-migrate tools: the dev tools' queue moves into dev/queue/tools/, once (the maintainer, 2026-10-21:
// "queue as a folder, ok"). Every item of work.md's Queue as main has it on GitHub, with the tools' inbox put on it
// first (inbox/tools/: the removals taken out, the new items in), becomes one file <slug>.item: its words unchanged, the
// number before its title dropped, so its Pinned and Queued lines stay. An inbox item with no Queued line gets one from
// its file's time. The counts before and after go in queue.log; a count that does not match removes the files made and
// exits 1: nothing moved. The inbox files used go to inbox/tools/done/. An item whose title is in the folder already is
// not written twice. Nothing left to move (work.md on main has no Queue, the inbox has no file): "already moved", exit
// 0. Else it prints "moved <N>" (N may be 0: the Queue is still in work.md, so the runner takes it out). Goes in the
// next part of the queue folder, once every lane has moved.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, statSync, unlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import * as queuedir from '../queuedir.mjs'
import { MARK, numbered, QUEUED, read, readable, unbulleted } from '../queuefile.ts'
import { folders } from '../world.mjs'

const f = folders()
const INBOX = join(f.t, 'inbox', 'tools')
const MARKER = 'migrated-tools.txt'                 // in the queue branch once the Queue's items were written
const noStop = (s) => s.replace(/\.+$/, '')

// The inbox's files that match <test>, by name (no dot file, as a glob)
function inbox(test) {
  try {
    return readdirSync(INBOX).filter((n) => !n.startsWith('.') && test(n)).sort().map((n) => join(INBOX, n))
  } catch {
    return []
  }
}
const inboxFiles = () => inbox((n) => n.endsWith('.item'))
const removalFiles = () => inbox((n) => n.startsWith('remove-') && n.endsWith('.txt'))

// work.md as main has it on GitHub, '' when git has none
const workText = () => spawnSync('git', ['-C', f.t, 'show', 'origin/main:./work.md'], { encoding: 'utf8' }).stdout ?? ''

// The Queue's items as texts: the number before the title dropped, the rest as written
function queueTexts(text) {
  if (!text.includes(MARK.queue)) return []
  const blocks = read(numbered(text, 'queue').text, 'queue').items   // an item written as a bullet is read too
  return blocks.filter((b) => readable(b)).map((b) => b.join('\n').trim().replace(/^\d+\. /, ''))
}

// An inbox item with its Queued: line (from the file's time when it has none)
function stamped(path, text) {
  if (QUEUED.test(text)) return text
  return text.replace(/\n+$/, '') + `\nQueued: ${ymdhm(new Date(statSync(path).mtimeMs))}`
}

// The inbox's .item files' texts, in file-name order, a "- " before the title dropped
const inboxItems = () => inboxFiles().map((path) => stamped(path, unbulleted(readFileSync(path, 'utf8').trim())))

// The title starts the inbox's remove-*.txt files name
const removals = () => removalFiles().map((p) => readFileSync(p, 'utf8').trim().split(/\r?\n/)[0] ?? '')
  .filter((l) => l !== '').map((l) => noStop(l.trim()))

// The texts to write: the Queue's items (not again once the marker says they were) and the inbox's, the removed ones and
// those in the folder already out
function planned(text) {
  const gone = removals()
  const have = queuedir.items('tools').map((i) => noStop(queuedir.titleOf(i.text)))
  const again = existsSync(join(queuedir.ROOT, MARKER))   // moved before: work.md's Queue only waits to go
  const texts = [...(again ? [] : queueTexts(text)), ...inboxItems()]
  return texts.filter((t) => !gone.some((g) => queuedir.titleOf(t).startsWith(g)) &&
    !have.includes(noStop(queuedir.titleOf(t))))
}

// [the files written, the count planned]. The files are taken back when they are not as many as planned. <add>: the
// queue folder's (a test's own loses one)
export function migrate(text, add = queuedir.add) {
  const texts = planned(text)
  const before = queuedir.items('tools').length
  const written = texts.map((t) => add('tools', queuedir.slug(queuedir.titleOf(t)), t))
  queuedir.say(`migration of the tools' queue: ${texts.length} planned, ${written.length} written`)
  if (queuedir.items('tools').length !== before + texts.length) {
    for (const name of written) if (existsSync(queuedir.pathOf('tools', name))) unlinkSync(queuedir.pathOf('tools', name))
    queuedir.say("migration of the tools' queue: the counts differ: nothing moved")
    return [[], texts.length]
  }
  return [written, texts.length]
}

// The inbox files used, to inbox/tools/done/
function moveInbox() {
  mkdirSync(join(INBOX, 'done'), { recursive: true })
  for (const path of [...inboxFiles(), ...removalFiles()]) renameSync(path, join(INBOX, 'done', path.slice(INBOX.length + 1)))
}

export function main(args) {
  if (args.length !== 1 || args[0] !== 'tools') {
    console.error('usage: run-queue.sh queue-migrate tools   the tools\' queue (work.md\'s Queue, inbox/tools/) into ' +
      'dev/queue/tools/, once')
    return 1
  }
  if (!queuedir.ensure()) {
    console.error('queue-migrate: the queue folder is not there (see queue.log)')
    return 1
  }
  queuedir.sync()                                   // the branch as origin has it: another Mac may have moved it
  const text = workText()
  if (!text.includes(MARK.queue) && !inboxFiles().length && !removalFiles().length) {
    console.log('already moved')
    return 0
  }
  const said = queuedir.locked(() => {              // the runner's sync waits: no half-made folder is committed
    const [written, count] = migrate(text)
    if (!written.length && count) return `queue-migrate: ${count} items planned, the folder did not match: nothing moved`
    moveInbox()
    writeFileSync(join(queuedir.ROOT, MARKER),
      "The tools' queue moved out of work.md and the tools' inbox into dev/queue/tools/.\n")
    queuedir.save(`migrated: ${written.length} items from work.md and the tools' inbox`)
    return `moved ${written.length}`
  })
  if (!said.startsWith('moved ')) {
    console.error(said)
    return 1
  }
  console.log(said)
  return 0
}
