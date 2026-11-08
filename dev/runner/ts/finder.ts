// The Refactor lane's finder pass (the maintainer, 2026-11-08 00:32, "go!" to the rename item that names it): when the
// Refactor queue has no item, a short pass reads the measures (clippy's pedantic lints, the slowest checks, the biggest
// files and functions) and queues an item for the worst few. Each item names its gain as a number (lints cleared, seconds
// saved, lines cut); a measure with no number queues no item. An item changes no behaviour: the tests pass unchanged.
// Pure: the runner's world comes in as a FinderWorld, the real one in finderworld.mjs.
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import type { Item } from './bugitems.ts'
import { slugOf } from './names.ts'

export const MOST_ITEMS = 3                         // a pass queues at most 3: the worst ones; the next pass finds the rest

export type Measure = { kind: 'lint' | 'slow' | 'file' | 'function'; what: string; number: number }

export type FinderWorld = {
  queued(): number                                  // the Refactor queue's items, built or waiting
  measures(): Measure[]                             // the readings now; [] when none could be read
  add(item: Item): { ok: boolean; said: string }    // queue-add, in the Refactor lane
  now(): Date
  say(line: string): void                           // a queue.log line
}

// What each kind of measure asks for, and the unit of its number
const ASK: { [kind in Measure['kind']]: { title: (m: Measure) => string; gain: (m: Measure) => string } } = {
  lint: { title: (m) => `Clear the clippy pedantic lint ${m.what} (${m.number}).`, gain: (m) => `${m.number} lints cleared` },
  slow: { title: (m) => `Make the check ${m.what} faster (${m.number} s).`, gain: (m) => `${m.number} s saved` },
  file: { title: (m) => `Split ${m.what} (${m.number} lines).`, gain: (m) => `${m.number} lines in the biggest file go down` },
  function: { title: (m) => `Cut ${m.what} into smaller functions (${m.number} lines).`, gain: (m) => `${m.number} lines in the biggest function go down` },
}

// The item of <m>, found at <at> ("2026-11-08 04:12"): S · behaviour; null when it has no number
export function findItem(m: Measure, at: string): Item | null {
  if (!(m.number > 0)) return null                  // no number, no item
  const ask = ASK[m.kind]
  const title = ask.title(m)
  const text = `**${title}** *(S · behaviour)* Found by the finder pass (${at}), measure: ${m.kind} ${m.what}, ${m.number}. ` +
    `Gain: ${ask.gain(m)}; say the new number in the commit. It changes no behaviour: the tests pass unchanged.`
  return { name: `refactor-find-${m.kind}-${slugOf(m.what)}`, title, text: text + '\n' }
}

// One pass: nothing while the Refactor queue has an item; else the worst measures, at most MOST_ITEMS, become items
export function finderPass(w: FinderWorld): void {
  if (w.queued() > 0) return
  const at = ymdhm(w.now())
  const items = w.measures().map((m) => findItem(m, at)).filter((i): i is Item => i !== null).slice(0, MOST_ITEMS)
  if (!items.length) return w.say('finder: the Refactor queue is empty and the measures show nothing to queue')
  for (const item of items) w.say(`finder: ${item.title} ${w.add(item).said}`)
}
