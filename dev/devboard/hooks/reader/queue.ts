// The feature runner's Queue, the bug runner's Bugs and the tests runner's Queue (dev/tests-work.md), each as its runner works it (the maintainer: the item being
// built "not highlighted" while Next up read main, which lags behind both runners): the item it builds first, marked,
// then its build folder's WORK.md list (the base it builds on) without that item, with its inbox's removals and items
// applied in place; main's when there is no build folder. And what waits for the maintainer (main's), the flaky
// tests of the last 7 days, the groom (runner/groom.py: state/groom.json), its asks only while their item is
// still listed, and the daily docs sweep (reader/docsweep.ts).
import type { Groom, Queue, QueueItem } from '../model.ts'
import { iso, when } from './clock.ts'
import { asRecord, out, readJson, splitLines, str, type Io } from './io.ts'
import { after, plain } from './text.ts'
import { inboxTitle, stillAsked, titlesIn } from './asks.ts'
import { docsSweep } from './docsweep.ts'
import { itemsIn } from './parked.ts'
import { queueParts } from './parts.ts'
import { specsFound, withSpec } from './spec.ts'
import { recentFlaky } from './flaky.ts'
import type { Files } from './paths.ts'
import { inboxItem, listed, tagOf, type Item } from './items.ts'

const same = (a: string, b: string) => !!a && !!b && plain(a) === plain(b)

// A WORK.md section's body, "" when it has none
export const section = (text: string, head: string) =>
  text.includes('\n## ' + head) ? after(text, '\n## ' + head).split('\n## ')[0]! : ''

// The *.item and remove-*.txt files of an inbox folder, in name order
async function inboxFiles(io: Io, folder: string, test: (name: string) => boolean) {
  const names = (await io.list(folder)).map((e) => e.name).filter((n) => !n.startsWith('.') && test(n)).sort()
  const files: { name: string; text: string }[] = []
  for (const name of names) files.push({ name, text: (await io.read(folder + '/' + name)) ?? '' })
  return files
}

// A runner's list as it works it, the item it builds first and marked, an item built in parts with its parts; and every
// title in it, tagged or not (for the groom's asks: reader/asks.ts). The list is main's: the build folder's copy can be
// days old (2026-10-17: a build paused since 10-15 showed 63 waiting, main had 50); it only tags the item it builds.
async function laneList(io: Io, f: Files, head: string, folder: string, inbox: string, building: string | null,
  file = 'WORK.md') {
  const own = f.work && file === 'WORK.md'            // another WORK.md given, for a check: the tests runner's has none
  const texts = own ? [(await io.read(f.work)) ?? ''] : f.work ? [''] : [await out(io, 'git', '-C', f.repo, 'show', 'origin/main:' + file),
    await out(io, 'git', '-C', folder, 'show', 'HEAD:' + file)]
  const text = texts.find((t) => t.includes('\n## ' + head)) ?? texts[0]!
  let found = listed(section(text, head))
  let titles = titlesIn(section(text, head))
  if (!f.work) {
    for (const r of await inboxFiles(io, inbox, (n) => n.startsWith('remove-') && n.endsWith('.txt'))) {
      const start = plain((splitLines(r.text)[0] ?? '').trim())
      found = found.filter((i) => !(start && i.title.startsWith(start)))
      titles = titles.filter((t) => !(start && t.startsWith(start)))
    }
    for (const it of await inboxFiles(io, inbox, (n) => n.endsWith('.item'))) {
      const item = inboxItem(it.text)
      const pos = Number(it.name.split('-')[0])
      if (item && Number.isInteger(pos)) found.splice(pos - 1, 0, item)
      titles.push(item ? item.title : inboxTitle(it.text))
    }
  }
  let now: Item | null = null
  if (building) {
    let tag: { size: string; kind: string } | null = found.find((i) => same(i.title, building)) ?? null
    if (!tag) {                                     // taken out of the list by its own build: its tag from elsewhere
      for (const t of [...texts, await out(io, 'git', '-C', folder, 'show', 'HEAD~1:' + file)]) {
        if ((tag = tagOf(t, building))) break
      }
    }
    now = { title: plain(building), size: tag?.size ?? '', kind: tag?.kind ?? '' }
    found = found.filter((i) => !same(i.title, building))
  }
  const list: QueueItem[] = []
  for (const [n, i] of [...(now ? [now] : []), ...found].entries()) {
    const parts = await queueParts(io, text, i.title)          // "5 parts · 1 shipped" (the item's own text)
    list.push(withSpec(io.tools, text, { ...i, n: n + 1, building: !!now && n === 0, ...(parts ? { parts } : {}) }))
  }
  return { list: await specsFound(io, list), titles: [...titles, ...(now ? [now.title] : [])] }
}

// The groom: when it looked, how many items it dropped, and what it asks the maintainer about; null before
async function groom(io: Io, f: Files): Promise<Groom | null> {
  const r = asRecord(await readJson(io, f.at('groom.json')))
  const at = iso(r.at)
  if (!at) return null
  const asks = Array.isArray(r.asks) ? r.asks.map(asRecord) : []
  return { when: when(at, io.now), dropped: Array.isArray(r.dropped) ? r.dropped.length : 0,
    asks: asks.map((a) => ({ list: str(a.list), title: str(a.title), why: str(a.why) })) }
}

export type Lists = Queue & { bugs: QueueItem[]; testfix: QueueItem[] }

// The groom's asks whose item is still in a list: both runners', Waiting, the inboxes or the tools' queue; all of them
// when WORK.md or work.md could not be read
async function asked(io: Io, f: Files, work: string, titles: string[]) {
  const record = await groom(io, f)
  const tools = await io.read(f.workMd)                     // the tools' own work.md
  if (!work || tools === null) return record
  return stillAsked(record, [...titles, ...titlesIn(section(tools, 'Queue')), ...titlesIn(section(tools, 'Waiting for the maintainer'))])
}

// The three runners' lists, what waits for the maintainer, the flaky tests of the last 7 days, the groom and the docs sweep
export async function queue(io: Io, f: Files, item: string | null, bug: string | null, test: string | null = null): Promise<Lists> {
  const { list: items, titles } = await laneList(io, f, 'Queue', f.workDir('dev'), f.inbox, item)
  const { list: bugs, titles: bugTitles } = await laneList(io, f, 'Bugs', f.workDir('bugs'), f.inbox + '/bugs', bug)
  const { list: testfix, titles: testTitles } = await laneList(io, f, 'Queue', f.workDir('testfix'), f.testsInbox, test,
    'dev/tests-work.md')
  const text = f.work ? (await io.read(f.work)) ?? '' : await out(io, 'git', '-C', f.repo, 'show', 'origin/main:WORK.md')
  const body = section(text, 'Waiting for the maintainer')
  const waiting = body.includes('\n') ? after(body, '\n') : body
  const questions = itemsIn(waiting)                        // each parked item and what it asks
  const parked = questions.map((p) => p.title)
  const flaky = recentFlaky((await io.read(f.flaky)) ?? '', io.now)
  return { next: items, count: items.length, parked, bugs, testfix,
    groom: await asked(io, f, text, [...titles, ...bugTitles, ...testTitles, ...parked]), flaky,
    docs: await docsSweep(io, f), questions }
}
