// VIP (the maintainer, 2026-10-27: "let it be a beautiful color [VIP] and [VIP] items ignore pause lines", "you can mark
// more than one this way"): any number of queue items marked to build first. The two commands, `run-queue.sh vip <lane>
// <item name or title start>` and `unvip`, are Rust's (board-window/src/queue/vip.rs): they keep state/vip-<lane>.json, a
// list in mark order (the item's file, title, who, when). This is the loop's side. The lane's loop (buildloop.ts; the
// tools runner's is Rust's, board-window/src/loops/) builds the marked items first, in the order marked, past the automatic waits only: the usage
// gate and the Bugs wait. Everything set by hand still holds them: Pause, Pause here, Stop, and a red health check. A
// mark waits for its loop to run. An item that ships (its move to done drops the mark: queuedir done), parks or leaves
// the queue drops off the list; a build cut off (usage limit, network) keeps its mark.
// Pure: the world comes in.
import { idOf, LANE_IDS, RUNNERS } from '../../devboard/hooks/reader/lanetable.ts'

export type VipMark = { item: string; title: string; who: string; at: string }

// The lanes that have a build loop (queue, bugs, testfix and tools): the queue folder, the queue.log tag, who runs it
export const VIP_LANES: Record<string, { folder: string; tag: string; runner: string }> = Object.fromEntries(
  RUNNERS.map((r) => [r.state, { folder: r.folder, tag: r.tag, runner: r.label }]))

export const vipFile = (lane: string, moved = true) => `vip-${moved ? idOf(lane) : lane}.json`   // moved: the ids are taken (LANE_IDS)
const oldFile = (lane: string) => `build-now-${lane}.json`   // the "Build now" request this replaces

type Files = {
  read(name: string): string                        // state/<name>, '' when none
  write(name: string, text: string): void
  remove(name: string): void
}

const isMark = (m: unknown): m is VipMark => !!m && typeof (m as VipMark).item === 'string' && typeof (m as VipMark).title === 'string'

const moved = (w: Pick<Files, 'read'>) => w.read(LANE_IDS) !== ''   // the lane files are named by the ids

const save = (w: Files, lane: string, list: VipMark[]) =>
  list.length ? w.write(vipFile(lane, moved(w)), JSON.stringify(list) + '\n') : w.remove(vipFile(lane, moved(w)))

// The lane's marks in mark order ([] when none or unreadable). A pending old build-now request goes first, once (this
// can go when no build-now file is left anywhere)
export function marks(w: Files, lane: string): VipMark[] {
  let list: VipMark[] = []
  try {
    const parsed = JSON.parse(w.read(vipFile(lane, moved(w))) || '[]')
    list = Array.isArray(parsed) ? parsed.filter(isMark) : []
  } catch { /* an unreadable list is no list */ }
  const text = w.read(oldFile(lane))
  if (!text) return list
  try {
    const { item, title, who, at } = JSON.parse(text)
    if (isMark({ item, title }) && !list.some((m) => m.item === item)) {
      list = [{ item, title, who: who ?? 'you', at: at ?? '' }, ...list]
      save(w, lane, list)
    }
  } catch { /* an unreadable old request is dropped */ }
  w.remove(oldFile(lane))
  return list
}

// The lane's marks as the loop sees them: those whose item left the queue (shipped, parked, removed) are dropped and the
// list written back; the first one not being shipped, else null. A queue that reads empty drops nothing (it may be mid-sync)
export function liveVip(w: Files, lane: string, names: string[], shipping: (title: string) => boolean): VipMark | null {
  if (!names.length) return null
  const list = marks(w, lane)
  const live = list.filter((m) => names.includes(m.item))
  if (live.length !== list.length) save(w, lane, live)
  return live.find((m) => !shipping(m.title)) ?? null
}

// More parts to build, by the item's text: its "Built in N parts" line, and the lines with "Part K" and "built" (also "Part 5, fifth slice built"), fewer than N.
// No "Built in" line: no more parts (2026-11-03, quiz: the mark stays to the last part)
export function moreParts(text: string): boolean {
  const total = Number(/Built in (\d+) parts/.exec(text)?.[1] ?? 0)
  return total > (text.match(/^.*\bPart \d+\b.*\bbuilt\b/gm) ?? []).length
}

// That one item's mark gone: its build ended (an item with more parts keeps it; its text is given)
export function vipDone(w: Files, lane: string, item: string, text = '') {
  if (moreParts(text)) return
  const list = marks(w, lane)
  if (list.some((m) => m.item === item)) save(w, lane, list.filter((m) => m.item !== item))
}
