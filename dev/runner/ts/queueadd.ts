// queue-add's pure parts (the tool: runner/ts/tools/queue-add.mjs): an item's title, the error record an error item
// names, and the line that says the place.
import { laneBy } from '../../devboard/hooks/reader/lanetable.ts'
import { pyRepr, words } from './pyform.ts'
import { BOLD } from './queuefile.ts'

const TESTS = laneBy('id', 'tests')!.state!         // the tests runner's lane (--lane tests): tmux, folders, turn
export const NOUN: { [lane: string]: string } = { bugs: 'bugs ', [TESTS]: 'tests ', tools: 'tools ', refactor: 'refactor ' }   // what the place
                                                    // line says before "place", by lane

// An item's bold title, one that runs onto its next lines too; '' when it never closes
export const title = (text: string) => new RegExp('^' + BOLD).exec(words(text))?.[1] ?? ''

// An item the errors triage queues (error-<id>) names its error record, so a commit or a removal that names it ends the
// record's Errors line whatever the item's title becomes (the maintainer, 2026-10-19: "are these always here?")
export function withRecord(name: string, text: string): string {
  const m = /^error-([0-9a-f]+)$/.exec(name)
  if (!m || new RegExp(`(^|[^0-9a-f])${m[1]}([^0-9a-f]|$)`).test(text)) return text
  return text + `\nError record: ${m[1]}.`
}

// "<noun>place N of M: after '<title>', before '<title>'" for the place <place> among the list's <items> (without the
// new one)
export function placeLine(noun: string, place: number, items: string[]): string {
  const before = place > 1 ? title(items[place - 2]!) : '(top)'
  const after = place <= items.length ? title(items[place - 1]!) : '(end)'
  return `${noun}place ${place} of ${items.length + 1}: after ${pyRepr(before)}, before ${pyRepr(after)}`
}
