// The daily docs sweep's queue item (tools/docsweep.mjs queues it; the session: docsweep.ts). One docs item for every
// page that drifted ("Docs sweep: <pages>.", S, M over 4 pages), a bullet per page with its drifts and its pictures to
// re-shoot in it. A page with a drift lists every picture it shows for re-shooting, each at its size now, with the
// README-pictures tooling, never by hand. A page under dev/ is the tools': swept only when DEV_PAGES names it (the
// maintainer, 2026-10-27: "A named list"), its item in the tools lane. A page a waiting sweep item names is left; a sweep item that waits in the queue folds into
// the new one, every Confirmed line kept. Pure: the pages, the pictures and their sizes come in.
import { BOLD } from './queuefile.ts'

export type Drift = { page: string; old: string; new: string; version: string }   // it still says <old>; <new> since
export type Picture = { page: string; picture: string; version: string }          // an old look ('': its page drifted)
export type Failed = { page: string; why: string }
export type Sweep = { at?: string; from?: string; upto?: string; finished?: boolean; drifts?: Drift[];
  pictures?: Picture[]; queued?: string[]; waiting?: string[]; failed?: Failed[] }   // state/docsweep.json
export type PageLines = [string, string[]]         // a page and its bullet lines

export const CONFIRMED = 'Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep ' +
  'everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).'
const OURS = [' still says ', ' no longer matches the app', ' shows an old look']   // the sweep's own titles, after the page
const IMAGE = /!\[[^\]]*\]\(\s*<?([^)\s>]+)|<img[^>]*\ssrc=["']([^"']+)/g
const PICTURE = /\.(png|jpe?g|gif|svg|webp)$/i
const RESHOOT = 'docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh)'
const NEW = 'Docs sweep: '
const MANY = 4                                      // pages: more is an M

// The dev pages the sweep also checks (the maintainer, 2026-10-27); every other page under dev/ stays out
export const DEV_PAGES = ['dev/README.md', 'dev/specs/devboard.md', 'dev/specs/model-effort-tree.md', 'dev/runner/charter.md']

// A page the sweep queues a fix for: one outside dev/, or a dev page on the list
export const swept = (page: string) => !page.startsWith('dev/') || DEV_PAGES.includes(page)

// The queue lane of a page's fix: a dev page is the tools', the rest the app's
export const laneOf = (page: string) => (page.startsWith('dev/') ? 'tools' : 'app')

// Words for a bold title: one line, no star (a "**" would end the bold)
const clean = (words: string) => words.replaceAll('*', '').split(/\s+/).filter(Boolean).join(' ')

// The picture links a page's text shows, as written (no web link, no anchor or query), in the order it shows them
export function pictureLinks(text: string): string[] {
  const links: string[] = []
  for (const m of text.matchAll(IMAGE)) {
    const link = (m[1] || m[2] || '').split('#')[0]!.split('?')[0]!
    if (PICTURE.test(link) && !/^[a-z]+:/.test(link)) links.push(link)
  }
  return links
}

// "<width> × <height> px" of a PNG's bytes, or "" when it is not one
export function pngSize(bytes: Uint8Array): string {
  const head = bytes.subarray(0, 24)
  const sign = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
  if (head.length < 24 || sign.some((b, i) => head[i] !== b)) return ''
  const view = new DataView(head.buffer, head.byteOffset, 24)
  return `${view.getUint32(16)} × ${view.getUint32(20)} px`
}

// One page's bullet: the page, then each drift and each picture to re-shoot, one level in; <sizeOf>: a picture's size
export function bullets(page: string, drifts: Drift[], pictures: Picture[], sizeOf: (picture: string) => string) {
  const lines = [`- ${page}`,
    ...drifts.map((d) => `  - It still says ${clean(d.old)}; it is ${clean(d.new)} since ${d.version}.`)]
  for (const p of pictures) {
    const since = p.version ? `, its look changed in ${p.version}` : ''
    const size = sizeOf(p.picture)
    lines.push(`  - Re-shoot ${p.picture}${since}: with ${RESHOOT}, at its size` + (size ? ` (${size})` : '') +
      ', never by hand.')
  }
  return lines
}

// The docs item of the sweep; pages: [page, its bullet lines]. S · docs, M over 4 pages. extra: the Confirmed lines of a
// waiting item it replaces that are not ours
export function item(pages: PageLines[], day: string, extra: string[] = []): string {
  const names = pages.map(([p]) => p)
  const lines = [`**${NEW}${names.join(', ')}.** *(${names.length > MANY ? 'M' : 'S'} · docs)*`,
    `The docs sweep of ${day} found ${names.length === 1 ? 'this page' : 'these pages'} no longer matching the app.`,
    ...pages.flatMap(([, lines]) => lines),
    'Change only what drifted; the page\'s other words stay.', CONFIRMED, ...extra]
  return lines.join('\n') + '\n'
}

const indent = (line: string) => line.length - line.trimStart().length

// [[page, its bullet lines]], the Confirmed lines that are not ours] of a waiting docs-sweep item's text, in the new
// form (a bullet per page, its lines one level in) or the old (one page: its title, bullets the page's)
export function sweepPages(text: string): { pages: PageLines[]; extra: string[] } {
  const lines = text.trim().split(/\r?\n/).map((l) => l.trimEnd())
    .map((l, i) => (i === 0 ? l.replace(/^\d+\. /, '') : !l.trimStart().startsWith('-') ? l.trim() : l))
  const extra = lines.filter((l) => l.startsWith('Confirmed:') && !l.startsWith(CONFIRMED.slice(0, 60)))
  const title = new RegExp('^' + BOLD).exec(lines[0] ?? '')?.[1] ?? ''
  const marks = lines.slice(1).filter((l) => l.trimStart().startsWith('- '))
  if (!title.startsWith(NEW)) {                     // the old form
    const page = title.split(' ')[0]!
    return { pages: [[page, [`- ${page}`, ...marks.map((l) => '  - ' + l.trim().slice(2))]]], extra }
  }
  const base = marks.length ? Math.min(...marks.map(indent)) : 0   // a Queue item's lines sit 3 in
  const pages: PageLines[] = []
  for (const l of marks) {
    const said = l.trim().slice(2)
    if (indent(l) === base) pages.push([said, [`- ${said}`]])
    else pages.at(-1)?.[1].push(`  - ${said}`)
  }
  return { pages, extra }
}

export const isSweep = (title: string) => title.startsWith(NEW) || OURS.some((o) => title.includes(o))

// The pages a waiting sweep item's title names
export const pagesOf = (title: string) => (title.startsWith(NEW)
  ? title.slice(NEW.length).replace(/\.+$/, '').split(', ').map((x) => x.trim()) : [title.split(' ')[0]!])

export const stillQueued = (page: string, titles: string[]) => titles.some((t) => isSweep(t) && pagesOf(t).includes(page))

// What the sweep did, in one line for queue.log
export function summary(r: Sweep): string {
  const queued = r.queued ?? []
  const waiting = r.waiting ?? []
  const failed = r.failed ?? []
  if (!(queued.length || waiting.length || failed.length)) return 'nothing drifted'
  const parts = [`${queued.length} queued` + (queued.length ? `: ${queued.join(', ')}` : '')]
  if (waiting.length) parts.push(`${waiting.length} already queued: ${waiting.join(', ')}`)
  if (failed.length) parts.push(`${failed.length} not queued: ` + failed.map((x) => `${x.page} (${x.why})`).join('; '))
  return parts.join(' · ')
}
