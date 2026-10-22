// The tools' own queue (work.md) as the tools runner changes it (tools/tools-work.mjs reads and writes the file; by
// hand: run-queue.sh tools-work). The item is the Queue's numbered block whose bold title is <title> (its full stop or
// not). The Queue is renumbered (queuefile.ts). done and park find no item when no Queue item has that title; done
// still writes its Done entry (the item built is done, wherever its line went meanwhile); park writes nothing unless it
// has the item's file. Pure: the text and the item file's text come in.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { type Block, BOLD, MARK, outside, read, readable, TAG, title, without, write } from './queuefile.ts'

const WIDTH = 120                                   // work.md's lines, as the maintainer writes them
const DONE = 'Done'
const WAITING = 'Waiting for the maintainer'

const noStop = (s: string) => s.replace(/\.+$/, '')
const same = (a: string, b: string) => noStop(a) === noStop(b)
const words = (text: string) => text.split(/\s+/).filter(Boolean).join(' ')
const len = (s: string) => [...s].length            // as Python's len counts: a character beyond the BMP is one

// The first Queue item it can read, as written, or null
function firstBlock(text: string): Block | null {
  if (!text.includes(MARK.queue)) return null
  return read(text, 'queue').items.find((b) => readable(b)) ?? null
}

// The first Queue item's bold title, or ""
export function first(text: string): string {
  const block = firstBlock(text)
  return block ? readable(block) : ''
}

// The first Queue item's whole text, its words on one line, or "": an item built in parts keeps its title and writes
// "Part N built" in its text, so the runner counts its builds by this (2026-10-08: the one-look item stopped the runner
// as "no progress" after two parts shipped)
export function whole(text: string): string {
  const block = firstBlock(text)
  return block ? words(block.join(' ')) : ''
}

// The first line of the Queue the runner cannot read as an item, or "": a line not indented that starts no item with a
// bold title (a bullet whose title never closes, "**title**" with no number) or sits in none (2026-10-08: six items
// queued as bullets waited six hours while the runner said "the tools' queue is empty")
export function unread(text: string): string {
  if (!text.includes(MARK.queue)) return ''
  const { intro, items } = read(text, 'queue')
  const lines = [...intro, ...items.flatMap((b) => (readable(b) ? b.slice(1) : b))]
  return lines.find(outside) ?? ''
}

// [<text> without the Queue item titled <title>, that item's block or null]
function take(text: string, name: string): [string, Block | null] {
  if (!text.includes(MARK.queue)) return [text, null]
  const { head, intro, items, tail } = read(text, 'queue')
  const found = items.find((b) => same(readable(b), name))
  if (!found) return [text, null]
  const left = without(intro, items, found)
  return [write(head, left.intro, left.items, tail, 'queue'), found]
}

// " *(S · bug)*" of an item's block, or ""
function tag(block: Block): string {
  const m = TAG.exec(block.join(' '))
  return m ? ` *(${m[1]} · ${m[2]})*` : ''
}

// An item's words after its title and tag, on one line
function ownText(block: Block): string {
  const all = block.map((line) => line.trim()).filter(Boolean).join(' ')
  return all.replace(new RegExp('^(?:\\d+\\. )?' + BOLD), '').trim().replace(TAG, '').trim()
}

// A bullet of work.md, wrapped as the maintainer writes them (Python's textwrap: lines of 120 at most, the next ones
// indented by 2, a long word never broken, nor at a hyphen)
function entry(text: string): string {
  const lines: string[] = []
  let cur = ''
  for (const word of words(text).split(' ').filter(Boolean)) {
    const room = WIDTH - (lines.length ? 2 : 0)
    if (!cur) cur = word
    else if (len(cur) + 1 + len(word) <= room) cur += ' ' + word
    else {
      lines.push(cur)
      cur = word
    }
  }
  if (cur) lines.push(cur)
  return lines.map((line, i) => (i ? '  ' + line : line)).join('\n')
}

// <bullet> at the end of the section <header>; a section missing is made after the Queue (no Queue: before Done, else
// at the end)
function add(text: string, header: string, bullet: string): string {
  const mark = `## ${header}\n`
  if (!text.includes(mark)) {
    // a section made after the Queue; the queue is a folder now: before Done
    const at = text.includes(MARK.queue) ? text.indexOf('\n## ', text.indexOf(MARK.queue) + 1)
      : text.indexOf(`\n## ${DONE}\n`)
    if (at < 0) return text.replace(/\n+$/, '') + `\n\n${mark}\n${bullet}\n`
    return text.slice(0, at + 1) + `${mark}\n${bullet}\n\n` + text.slice(at + 1)
  }
  const start = text.indexOf(mark) + mark.length
  const next = text.indexOf('\n## ', start)
  const end = next < 0 ? text.length : next + 1
  const kept = text.slice(start, end).replace(/\n+$/, '')
  return text.slice(0, start) + (kept.trim() ? kept + '\n' : '\n') + bullet + '\n' + (end < text.length ? '\n' : '') +
    text.slice(end)
}

// An item's block from its file's text in the queue folder ("1. " before its bold title, as a Queue item has), or null
const fromFile = (fileText: string | null) => (fileText === null ? null : ('1. ' + fileText.trim()).split('\n'))

export type Changed = { text: string; found: boolean }

// The item out of the Queue, at the end of "## Done" with its commit and a paragraph of what it did; the title and tag
// from <fileText> (its file in dev/queue/tools/) when no Queue item has the title
export function done(text: string, name: string, sha: string, summary: string, fileText: string | null): Changed {
  const [rest, taken] = take(text, name)
  const block = taken ?? fromFile(fileText)
  const head = block ? `- **${title(block)}**${tag(block)}` : `- **${name}**`
  return { text: add(rest, DONE, entry(`${head} ${sha}: ${summary}`)), found: block !== null }
}

// The item out of the Queue, under "## Waiting for the maintainer" (made after the Queue when missing) with why, the
// branch kept for a look ("none": nothing was committed) and its own text, to put it back by hand once settled; the
// text from <fileText> (its file in dev/queue/tools/) when no Queue item has the title
export function park(text: string, name: string, why: string, branch: string, fileText: string | null, now: Date):
  Changed {
  let [rest, block] = take(text, name)
  if (block === null) [rest, block] = [text, fromFile(fileText)]   // the queue is a folder: the item's own file
  if (block === null) return { text, found: false }
  const kept = branch !== 'none' ? `Its branch: ${branch} (git log -p origin/main..${branch}).` : 'Nothing was committed.'
  const said = `- **${title(block)}**${tag(block)} Parked by the tools runner on ${ymdhm(now)}: ${noStop(why)}. ${kept} ` +
    `Back into the queue (run-queue.sh queue-add --lane tools) once settled. The item: ${ownText(block)}`
  return { text: add(rest, WAITING, entry(said)), found: true }
}

// <text> without the Queue section: its header, intro and items, up to the next "## " header
export function unqueue(text: string): string {
  const start = text.indexOf(MARK.queue)
  if (start < 0) return text
  const end = text.indexOf('\n## ', start)
  return text.slice(0, start) + (end >= 0 ? text.slice(end + 1) : '')
}

// True when work.md has a Queue: done of an item no Queue has is fine when it has none (the folder has the item)
export const hasQueue = (text: string) => text.includes(MARK.queue)
