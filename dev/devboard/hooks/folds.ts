// A click on a card's title line folds the card to that line, another opens it (the maintainer, 2026-10-09: "I don't
// want show/hide I want to be able to click the header of any card and collapse it"). A dim ▾ (open) or ▸ (folded)
// before the title says it folds (ui/Card.tsx); a folded card keeps its title line's words. Which cards are folded is
// kept in the board's own store, for every session and past a reload (foldsio.ts); a card never clicked is as at
// first: Errors, Notifications, Sessions, Sessions' other sessions on this Mac, the Tools lane and Usage on a calm week folded, the rest open (Usage keeps a fold for
// a calm week, "usage-calm", and one for the rest, "usage").
// Pure, no $.
import { LANES } from './lanes.ts'
import { GROUPS } from './lanegroups.ts'

// The cards that fold, by their key on the board: each lane's heading, its In flight, its queue, its Done and its Parked, each Watch
// card, then the rest. Every card with a title line is here (tests/folds.test.ts finds any left out)
export const FOLDS = [...GROUPS.map((g) => g.key), ...LANES.flatMap((l) => [l.keys.card, l.queue.list, l.done.list, l.parked.list]), 'watch-card', 'watch-card-bugs', 'watch-card-testfix',
  'runners', 'now', 'settings', 'usage', 'usage-calm', 'released', 'waiting', 'stuck', 'errors', 'notify', 'sessions', 'log']
// A fold inside a card, opened by a line of its own: Sessions' other Claude sessions on this Mac (its blue ›)
export const AWAY = 'sessions-away'
const FOLDABLE = [...FOLDS, AWAY]
export const FIRST_FOLDED = ['errors', 'notify', 'sessions', 'group-tools', 'usage-calm', AWAY]

// The cards the person folded (true) or opened (false); a card not in it is as at first
export type Folded = Record<string, boolean>

// The card keyed `card` is folded now; a card that does not fold never is
export const folded = (folds: Folded, card: string) => FOLDABLE.includes(card) && (folds[card] ?? FIRST_FOLDED.includes(card))

// The folds with the card's flipped
export const flip = (folds: Folded, card: string): Folded => ({ ...folds, [card]: !folded(folds, card) })

// The folds kept: each a card that folds and true or false; anything else left out
export function foldsOf(kept: unknown): Folded {
  if (!kept || typeof kept !== 'object' || Array.isArray(kept)) return {}
  return Object.fromEntries(Object.entries(kept).filter(([card, v]) => FOLDABLE.includes(card) && typeof v === 'boolean'))
}

// What to keep after a click on `card`: the folds kept so far (another session's too), that card as `folds` has it
export const keptWith = (kept: unknown, card: string, folds: Folded): Folded => ({ ...foldsOf(kept), [card]: folded(folds, card) })
