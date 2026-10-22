// queue-add's pure parts (the tool: runner/ts/tools/queue-add.mjs): an item's title, the error record an error item
// names, the list as the runner will see it at its next look (without the item being built, with the inbox's pending
// removals and items applied), and the line that says the place.
import { pyRepr, words } from './pyform.ts'
import { BOLD } from './queuefile.ts'

export const TESTS = 'testfix'                      // the tests runner's lane (--lane tests): tmux, folders, turn
export const NOUN: { [lane: string]: string } = { bugs: 'bugs ', [TESTS]: 'tests ', tools: 'tools ' }   // what the place
                                                    // line says before "place", by lane
const TAGS = ['[bugs] ', '[testfix] ']              // the other lanes' queue.log prefixes the feature runner's leaves out

// An item's bold title, one that runs onto its next lines too; '' when it never closes
export const title = (text: string) => new RegExp('^' + BOLD).exec(words(text))?.[1] ?? ''

// An item the errors triage queues (error-<id>) names its error record, so a commit or a removal that names it ends the
// record's Errors line whatever the item's title becomes (the maintainer, 2026-10-19: "are these always here?")
export function withRecord(name: string, text: string): string {
  const m = /^error-([0-9a-f]+)$/.exec(name)
  if (!m || new RegExp(`(^|[^0-9a-f])${m[1]}([^0-9a-f]|$)`).test(text)) return text
  return text + `\nError record: ${m[1]}.`
}

// The title of the item the lane's runner builds now, from queue.log's last "start:" line of that lane (<prefix>: its
// lines' start, '' the feature runner's); null when none
export function building(log: string[], prefix: string): string | null {
  const starts = log.filter((l) => l.includes(` ${prefix}start: `) && (prefix || !TAGS.some((t) => l.includes(t))))
  const last = starts.at(-1)
  if (last === undefined) return null
  return last.slice(last.indexOf('start: ') + 'start: '.length).split(' (while')[0]!.replace(/\.+$/, '')
}

// The list as the runner will see it at its next look: <items> its texts now, without the one being built
// (<built>), each item whose title starts so dropped (<removals>: the inbox's remove-*.txt first lines), each pending
// item put at its place (<adds>: the inbox's <NN>-<name>.item files, by name: [NN, text])
export function pending(items: string[], built: string | null, removals: string[], adds: [number, string][]): string[] {
  let out = items.filter((i) => !(built && title(i).replace(/\.+$/, '') === built))
  for (const start of removals) {
    const want = start.replace(/\.+$/, '')
    if (want) out = out.filter((i) => !title(i).startsWith(want))
  }
  for (const [pos, text] of adds) {
    const at = pos - 1                              // Python's list.insert
    out.splice(at < 0 ? Math.max(0, out.length + at) : at, 0, text)
  }
  return out
}

// "<noun>place N of M: after '<title>', before '<title>'" for the place <place> among the list's <items> (without the
// new one)
export function placeLine(noun: string, place: number, items: string[]): string {
  const before = place > 1 ? title(items[place - 2]!) : '(top)'
  const after = place <= items.length ? title(items[place - 1]!) : '(end)'
  return `${noun}place ${place} of ${items.length + 1}: after ${pyRepr(before)}, before ${pyRepr(after)}`
}
