// The Jira card's facts: the story, its subtasks and the tickets they link to, each with status, assignee ("you"),
// where it hangs in the tree and Jira's words for the link, and a linked one's PRs in any repo (linked.ts); and what
// others changed since the board's "seen" for that ticket (the person presses "mark read"), else since the story's last
// Jira sync. Read only.
import type { Jira, JiraTicket } from '../model.ts'
import { JiraError, type Facts, type JiraEvent, type JiraIssue } from './facts.ts'
import { linkedPrs } from './linked.ts'
import { CLOSED, pool } from './words.ts'

// A Jira time as ms, or null: "2026-10-06T09:05:00.000+0000"
export function when(iso: string | undefined): number | null {
  const t = String(iso || '').trim().replace(/\.\d+/, '').replace(/([+-]\d\d)(\d\d)$/, '$1:$2')
  if (!/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(Z|[+-]\d\d:\d\d)$/.test(t)) return null
  const ms = Date.parse(t)
  return Number.isNaN(ms) ? null : ms
}

const WHOLE = ['description', 'summary', 'Acceptance Criteria', 'environment']

// One ticket's changes, oldest first, with each run of one field changed by one person within 10 minutes as one change
// from the first value to the last (Closed → Reopened → In Progress → Pending is Closed → Pending)
export function chains(events: JiraEvent[]): JiraEvent[] {
  const out: JiraEvent[] = []
  for (const e of events) {
    const last = out.at(-1)
    const a = when(e.at)
    const b = last ? when(last.at) : null
    if (last && e.kind === 'change' && last.kind === 'change' && e.who === last.who && e.field === last.field && a !== null && b !== null &&
        a - b <= 10 * 60 * 1000) {
      Object.assign(last, { to: e.to, at: e.at, via: [...(last.via || []), e.from || ''] })
      continue
    }
    out.push({ ...e, via: [] })
  }
  return out
}

// A change in a few plain words: "assigned to you", "status: Closed → Pending", "description changed"
export function wording(e: Pick<JiraEvent, 'kind' | 'field' | 'from' | 'to' | 'what' | 'via'>): string {
  if (e.kind === 'comment') return 'comment: ' + (e.what || '')
  const [field, old, now] = [e.field || '', e.from || '', e.to || '']
  if (WHOLE.includes(field)) return field + ' changed'
  if (field === 'assignee') return now ? 'assigned to ' + now : 'unassigned'
  const path = old === now ? [old, ...(e.via || []), now] : [old, now]       // there and back: every stop
  return field + ': ' + path.map((x) => x || '-').join(' → ')
}

// A Jira comment body (Atlassian document format) as its first line of text
export function adfFirstLine(node: unknown): string {
  const parts: string[] = []
  const walk = (n: unknown) => {
    if (Array.isArray(n)) return n.forEach(walk)
    if (!n || typeof n !== 'object') return
    const o = n as { type?: string; text?: string; content?: unknown[] }
    if (o.type === 'text') parts.push(o.text || '')
    else if ((o.type === 'hardBreak' || o.type === 'paragraph') && parts.length && !parts.at(-1)!.endsWith('\n')) parts.push('\n')
    for (const c of o.content || []) walk(c)
  }
  walk(typeof node === 'string' ? { type: 'text', text: node } : node)
  return (parts.join('').trim().split(/\r?\n/).map((l) => l.trim()).find(Boolean) || '').slice(0, 160)
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
const two = (n: number) => String(n).padStart(2, '0')
const day = (ms: number) => new Date(ms).toDateString()

export async function jiraCard(facts: Facts, storyKey: string, subKeys: string[], seen: Record<string, string>, synced: string): Promise<Jira> {
  let own: JiraIssue[]
  let others: JiraIssue[]
  try {
    own = await facts.jiraIssues([storyKey, ...subKeys])
    const mine = new Set(own.map((i) => i.key))
    const linked = [...new Set(own.flatMap((i) => i.links))].filter((k) => !mine.has(k)).sort((a, b) => Number(a > b) - Number(a < b)).slice(0, 12)
    others = linked.length ? await facts.jiraIssues(linked) : []
  } catch (failure) {
    if (!(failure instanceof JiraError)) throw failure
    return { ok: false, why: failure.message, tickets: [], events: [], new: 0 }
  }
  const rel = (i: JiraIssue) => (i.key === storyKey ? 'story' : subKeys.includes(i.key) ? 'subtask' : 'linked')
  const order = { story: 0, subtask: 1, linked: 2 }
  const tickets = [...own, ...others].sort((a, b) => order[rel(a)] - order[rel(b)] || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0))
  // Each linked ticket hangs under the first of the story's own tickets that links it, the story first, with the link's
  // words from that side ("implements XY-18", "blocked by ABC-3326")
  const via = new Map<string, [string, string]>()
  for (const i of tickets) if (rel(i) !== 'linked') for (const k of i.links) if (!via.has(k)) via.set(k, [i.key, i.how?.[k] || 'linked'])
  const now = await facts.nowMs()
  const prs = await linkedPrs(facts, tickets.filter((t) => rel(t) === 'linked').map((t) => t.key), now)
  const shownAt = (ms: number) => {
    const d = new Date(ms)
    return day(ms) === day(now) ? `${two(d.getHours())}:${two(d.getMinutes())}` : `${MONTHS[d.getMonth()]} ${d.getDate()}`
  }
  const news = async (t: JiraIssue) => {
    const base = when(seen[t.key]) ?? when(synced)
    const updated = when(t.updated)
    if (base !== null && updated !== null && updated <= base) return []
    let found: JiraEvent[]
    try {
      found = (await facts.jiraEvents(t.key)).filter((e) => when(e.at) !== null && (base === null || when(e.at)! > base))
    } catch (failure) {
      if (failure instanceof JiraError) return []
      throw failure
    }
    if (rel(t) === 'linked') {
      // Another team's ticket: its status, its assignee and its comments; not its field moves (a roadmap's Rank and
      // Roadmap, labels). The maintainer, 2026-10-07, on XY-18's three roadmap lines in BIL-018's card.
      found = found.filter((e) => e.kind === 'comment' || e.field === 'status' || e.field === 'assignee')
    }
    return chains(found).filter((e) => e.who !== 'you').map((e) => ({ key: t.key, at: shownAt(when(e.at)!), who: e.who, kind: e.kind,
      what: wording(e), url: e.url, sort: when(e.at)! }))
  }
  const events = (await pool(tickets, 6, news)).flat().sort((a, b) => a.sort - b.sort).map(({ sort: _, ...e }) => e)
  const site = await facts.jiraSite()
  return {
    ok: true, why: '', new: events.length, events: events.slice(-30),
    tickets: tickets.map((t): JiraTicket => ({
      key: t.key, rel: rel(t), summary: t.summary, status: t.status,
      via: rel(t) === 'linked' ? via.get(t.key)?.[0] || '' : rel(t) === 'subtask' ? storyKey : '',
      how: rel(t) === 'linked' ? via.get(t.key)?.[1] || '' : '',
      assignee: t.assignee, updated: t.updated, closed: CLOSED.has(t.status.toLowerCase()), url: site + '/browse/' + t.key,
      ...(prs.has(t.key) ? { prs: prs.get(t.key) } : {}),
    })),
  }
}

// The card's keys with their `updated`, as the change probe (hooks/jira.ts) compares them with its own answer
export const stampsOf = (card: Jira): Record<string, string> => Object.fromEntries(card.tickets.map((t) => [t.key, t.updated]))

// Whether the probe's answer differs from the known: a key more or fewer, or an `updated` that moved
export function stampsDiffer(known: Record<string, string>, probed: Record<string, string>): boolean {
  const keys = Object.keys(known)
  return keys.length !== Object.keys(probed).length || keys.some((k) => known[k] !== probed[k])
}

// The <updated> of a ticket's export in the story folder, as an ISO time: when the story was last synced
export function xmlUpdated(text: string | null): string {
  const m = text ? /<item>[\s\S]*?<updated>([\s\S]*?)<\/updated>/.exec(text) : null
  const ms = m ? Date.parse(m[1]!.trim()) : Number.NaN
  if (Number.isNaN(ms)) return ''
  const d = new Date(ms)
  return `${d.getUTCFullYear()}-${two(d.getUTCMonth() + 1)}-${two(d.getUTCDate())}T${two(d.getUTCHours())}:${two(d.getUTCMinutes())}:${two(d.getUTCSeconds())}+0000`
}
