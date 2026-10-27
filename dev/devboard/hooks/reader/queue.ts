// The feature runner's Queue, the bug runner's Bugs and the tests runner's Queue, each as its runner works it (the
// maintainer: the item being built "not highlighted" while Next up read main, which lags behind both runners): the
// item it builds first, marked, then the items of the lane's folder dev/queue/<lane>/ (reader/queuefolder.ts) in the groom's order. And what waits
// for the maintainer (dev/queue/parked/<lane>/: reader/lanepark.ts), the flaky tests of the last 7 days, the groom
// (run-queue.sh groom: state/groom.json), its asks only while their item is still queued or parked, and the daily
// docs sweep (reader/docsweep.ts).
import type { Groom, Queue, QueueItem } from '../model.ts'
import { iso, when } from './clock.ts'
import { asRecord, readJson, str, type Io } from './io.ts'
import { after, plain } from './text.ts'
import { inboxTitle, stillAsked } from './asks.ts'
import { docsSweep } from './docsweep.ts'
import { requested, withNext } from './buildnow.ts'
import { queueParts } from './parts.ts'
import { specsFound, withSpec } from './spec.ts'
import { recentFlaky } from './flaky.ts'
import type { Files } from './paths.ts'
import { inboxItem, sameTitle } from './items.ts'
import { folderItems, folderText, LANES, type Lane } from './queuefolder.ts'

// A WORK.md section's body, "" when it has none (the runner's list readers: runner/ts/inbox.ts, testbatch.ts)
export const section = (text: string, head: string) =>
  text.includes('\n## ' + head) ? after(text, '\n## ' + head).split('\n## ')[0]! : ''

// A lane's list as its runner works it: the item it builds first and marked, then its folder's items (dev/queue/<lane>/:
// each item with its own text), an item built in parts with its parts; and every title in it, tagged or not (for the
// groom's asks: reader/asks.ts). The building item's tag is from its file, which may have moved to done/<lane>/.
async function laneList(io: Io, f: Files, lane: Lane, building: string | null) {
  let all = (await folderItems(io, f, lane)) ?? []
  if (building) {
    const own = all.find((x) => sameTitle(x.item.title, building))
    const text = own?.text ?? (await folderText(io, f, building, [lane])) ?? ''   // its file may be in done/<lane>/ already
    const tag = own?.item ?? inboxItem(text)
    const now = { title: plain(building), size: tag?.size ?? '', kind: tag?.kind ?? '' }
    all = [{ item: now, text }, ...all.filter((x) => !sameTitle(x.item.title, building))]
  }
  const list: QueueItem[] = []
  for (const [n, x] of all.entries()) {
    const parts = await queueParts(io, x.text, x.item.title)            // "5 parts · 1 shipped" (the item's own text)
    list.push(withSpec(io.tools, x.text, { ...x.item, n: n + 1, building: !!building && n === 0, ...(parts ? { parts } : {}) }))
  }
  return { list: withNext(await specsFound(io, list), await requested(io, f, lane)), titles: all.map((x) => x.item.title) }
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

// The groom's asks whose item is still in a lane or parked (dev/queue/parked/<lane>/); <titles>: the three runners' lists'
// titles, and the tools' queue is read here
async function asked(io: Io, f: Files, titles: string[]) {
  const record = await groom(io, f)
  const kept = ((await folderItems(io, f, 'tools')) ?? []).map((x) => x.item.title)       // then the parked ones
  for (const lane of LANES) {
    for (const e of await io.list(f.queue + '/parked/' + lane)) {
      if (e.name.endsWith('.item') && !e.name.startsWith('.')) {
        kept.push(inboxTitle((await io.read(f.queue + '/parked/' + lane + '/' + e.name)) ?? ''))
      }
    }
  }
  return stillAsked(record, [...titles, ...kept])
}

// The three runners' lists, the flaky tests of the last 7 days, the groom and the docs sweep
export async function queue(io: Io, f: Files, item: string | null, bug: string | null, test: string | null = null): Promise<Lists> {
  const { list: items, titles } = await laneList(io, f, 'app', item)
  const { list: bugs, titles: bugTitles } = await laneList(io, f, 'bugs', bug)
  const { list: testfix, titles: testTitles } = await laneList(io, f, 'tests', test)
  const flaky = recentFlaky((await io.read(f.flaky)) ?? '', io.now)
  return { next: items, count: items.length, bugs, testfix, groom: await asked(io, f, [...titles, ...bugTitles, ...testTitles]), flaky,
    docs: await docsSweep(io, f) }
}
