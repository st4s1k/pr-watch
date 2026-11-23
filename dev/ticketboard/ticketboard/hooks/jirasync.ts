// When the story's exports need a new save (hooks/jira.ts): the story's own tickets changed in Jira, not a linked one.
import type { Jira } from './model.ts'
import { stampsDiffer } from './reader/jira.ts'

// The probe's times without the card's linked tickets: a new subtask (not on the card yet) still counts as the story's
export function ownStamps(card: Jira, stamps: Record<string, string>): Record<string, string> {
  const linked = new Set(card.tickets.filter((t) => t.rel === 'linked').map((t) => t.key))
  return Object.fromEntries(Object.entries(stamps).filter(([k]) => !linked.has(k)))
}

// A save is due when the times differ from the last save, and from the last try (a failed save waits for the next change)
export const syncDue = (kept: Record<string, string>, tried: Record<string, string> | null, own: Record<string, string>) =>
  stampsDiffer(kept, own) && stampsDiffer(tried ?? {}, own)
