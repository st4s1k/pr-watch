// The fold proposal after a queue-add (the add itself is Rust's: board-window/src/cmds/queueadd.rs; the tool: runner/ts/tools/queue-propose.mjs):
// an item's title and propose.
import { words } from './pyform.ts'
import { BOLD } from './queuefile.ts'

// An item's bold title, one that runs onto its next lines too; '' when it never closes
export const title = (text: string) => new RegExp('^' + BOLD).exec(words(text))?.[1] ?? ''

export interface ProposeWorld {
  overlap(id: string): string[]                     // the lines of `run-queue.sh overlap <id>`: "<lane>/<id> (<title>): <files>"; none when it gave no answer
  building(title: string): boolean                  // the lane builds that item now
  session(prompt: string): Promise<string>          // a short session on the question; its answer's text ('' when none)
  print(line: string): void
}

// The queued items of <lane> that share files with the new item <id>, building ones and later ones out: [{ id, title }]
const sharing = (w: ProposeWorld, lane: string, id: string) => w.overlap(id).flatMap((line) => {
  const m = new RegExp(`^${lane}/(\\S+) \\((.*)\\): `).exec(line)    // "<lane>/<id> later (...)" is a later item: no match
  return m && !w.building(m[2]!) ? [{ id: m[1]!, title: m[2]! }] : []
})

const QUESTION = (lane: string, id: string, text: string, same: { id: string; title: string }[]) =>
  `The new item ${id} was just queued in the ${lane} queue:\n\n${text}\n\nThese queued items of the same lane name the same files: ` +
  `${same.map((s) => `${s.id} (${s.title})`).join('; ')}. Their files: {TOOLS}/queue/${lane}/<id>.json and {TOOLS}/queue/items/<id>.md. ` +
  'Read them, with the new item (read only; change nothing). Should the new item be folded with one or more of them into one item? ' +
  'Fold only when both change the same code (the same function, command or screen part) for the same goal, or ask the same ' +
  'thing; a file both only name is no reason. Items linked by Needs stay apart. An item is built whole in one session, up to XL. ' +
  'End with exactly one last line: `FOLD <S|M|L|XL> <id> <id>... · <the fold\'s title>` (the ids: the new item and the ones it ' +
  'folds with) or `ALONE`.'

// After queue-add saved the new item <id> of <lane> (<text> its words): ask a session whether it folds with the items that
// share its files; print the fold command for the maintainer's yes. The item stays queued alone whatever comes back
export async function propose(w: ProposeWorld, lane: string, id: string, text: string): Promise<void> {
  const same = sharing(w, lane, id)
  if (!same.length) return                          // nothing to fold with: no session
  const last = (await w.session(QUESTION(lane, id, text, same))).split('\n').map((l) => l.trim().replace(/^`+|`+$/g, ''))
    .filter((l) => /^(FOLD |ALONE$)/.test(l)).at(-1) ?? ''
  const m = /^FOLD (S|M|L|XL) ((?:\S+ )+)· (.+)$/.exec(last)
  const ids = m ? m[2]!.trim().split(' ') : []
  const titles = ids.map((i) => (i === id ? title(text) : same.find((s) => s.id === i)?.title))
  if (!m || ids.length < 2 || !ids.includes(id) || titles.includes(undefined)) {
    w.print('queued alone')
    return
  }
  w.print(`Fold proposed: ${m[3]} with ${titles.join('; ')}. Ask the maintainer yes or no. On a yes, run: ` +
    `run-queue.sh queuedir fold ${lane} ${m[1]} "${m[3]}" ${ids.join(' ')}`)
}
