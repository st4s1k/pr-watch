// The flow watch's fourth signal, Truth (flow.ts, flowlook.ts): a kept PR or ticket step that GitHub or Jira contradicts.
// The facts come from PR Watch's own files, no API call: a card list of open PRs, the merged list, the tickets' Jira
// rows. Each table says in its truth column which facts a state allows (the app's bin/tickets/prstates.py, states.py);
// a side whose file is over 10 min old has no facts (unknown: no signal, and an open one stays as it was). Pure: texts in, signals and an item out.
import { iso } from '../../devboard/hooks/reader/clock.ts'
import type { Item } from './bugitems.ts'
import type { Signal, Table } from './flow.ts'

export type Side = {
  table: string; key: string; state: string; since: string   // the state the app keeps for the key, and since when
  facts: string[]                                   // what the outside says: GitHub's open, conflicts, failing, merged, gone; Jira's category
  source: 'GitHub' | 'Jira'; says: string           // Jira's own status word
}

const FRESH = 10                                    // minutes a file may be old
const WORDS: Record<string, string> = { merged: 'merged', gone: 'not open', open: 'open', conflicts: 'conflicts with main',
  failing: 'a check failing' }
const LINE = /^Flow: (\S+): the app says (.+), (GitHub|Jira) says (.+)$/

const json = (text: string): any => {
  try {
    return JSON.parse(text)
  } catch {
    return null
  }
}
const fresh = (at: unknown, now: Date) => {
  const when = iso(at)
  return !!when && (now.getTime() - when.getTime()) / 60000 <= FRESH
}

// The keys a table keeps a state for: [{ key, state, since }]
const keptIn = (text: string, table: string) => Object.entries(json(text)?.[table] ?? {})
  .flatMap(([key, e]: [string, any]) => typeof e?.state === 'string' ? [{ key, state: e.state as string, since: String(e.at ?? '') }] : [])

// The kept PRs against the cards (dashboard-cards.json), the merged list and myprs/states.json; a PR whose repo is
// unknown this look (the cards old, the repo missing or failed) has no facts
export function prSides(cards: string, merged: string, kept: string, now: Date): Side[] {
  const got = json(cards)
  const old = !fresh(got?.fetchedAt, now)
  const done = Object(old ? null : json(merged))
  return keptIn(kept, 'pr').map((k): Side => {
    const [repo, number] = k.key.split('#')
    const open = old ? null : got.repos?.[repo!]
    const known = Array.isArray(open?.mine) && !open.error
    const card = known && open.mine.find((c: any) => String(c?.number) === number)
    const facts = !known ? [] : card ? ['open', ...(card.mergeable === 'CONFLICTING' ? ['conflicts'] : []),
      ...(card.ci?.state === 'red' ? ['failing'] : [])] : [Object.hasOwn(done, k.key) ? 'merged' : 'gone']
    return { table: 'pr', ...k, facts, source: 'GitHub', says: '' }
  })
}

// The kept ticket steps against the Jira rows (tickets/read.json) and tickets/states.json; no facts for a step with no
// row, or when the rows are old
export function ticketSides(read: string, kept: string, now: Date): Side[] {
  const got = json(read)
  const rows = fresh(got?.at, now) && Array.isArray(got.rows) ? got.rows : []
  return keptIn(kept, 'step').map((k): Side => {
    const row = rows.find((r: any) => r?.key === k.key)
    const facts = typeof row?.category === 'string' ? [row.category] : []
    return { table: 'step', ...k, facts, source: 'Jira', says: String(row?.status ?? row?.category ?? '') }
  })
}

const idOf = (s: Side) => `truth ${s.table} ${s.key} ${s.state}`

// The ids of the sides with no facts this look: their signals stay as they were, never closed by a file that is old
export const unknownIds = (sides: Side[]) => new Set(sides.filter((s) => s.facts.length === 0).map(idOf))

// A signal for each side whose facts the table's truth column does not allow for its state; a state not in it is not checked
export function truths(sides: Side[], tables: Table[]): Signal[] {
  return sides.flatMap((s): Signal[] => {
    const t = tables.find((x) => x.name === s.table)
    const allowed = t?.truth[s.state]
    const bad = allowed ? s.facts.filter((f) => !allowed.includes(f)) : []
    if (bad.length === 0) return []
    const says = s.source === 'Jira' ? s.says : bad.map((f) => WORDS[f] ?? f).join(' and ')
    return [{ id: idOf(s), kind: 'truth', key: s.key, table: s.table, state: s.state,
      since: s.since, line: `Flow: ${s.key}: the app says ${t!.labels[s.state] ?? s.state}, ${s.source} says ${says}` }]
  })
}

// The S · bug item of a truth signal, found at <at> ("2026-10-28 19:55")
export function truthItem(s: Signal, at: string): Item {
  const [, , app = '', source = '', says = ''] = LINE.exec(s.line) ?? []
  const title = `${s.key}: the app says ${app}, ${source} says ${says}.`
  const text = `**${title}** *(S · bug)* Found by the flow watch on ${at}: PR Watch keeps ${s.key} in ${app} since ` +
    `${s.since}; its last ${source} read says ${says}. Find why the check did not move it (state-machine.log, ` +
    "bin/tickets/prkeep.py or the ticket's step moves); fix the move, or the truth column (bin/tickets/prstates.py, " +
    'states.py) when the pair is right.\n'
  return { name: `flow-truth-${s.table}-${s.key.replace(/[^A-Za-z0-9]+/g, '-')}`, title, text }
}
