// The API credit's record (state/api-credit.json; the maintainer, 2026-10-24: "Add an API credit switch"): the dollars
// spent on the key since the switch went on, the sum of each keyed session's total_cost_usd, and each session's time and
// cost for 8 days (the Usage card's $ bars; the maintainer, 2026-10-24: "gotta visualize cloud or api usage in chart
// somehow"). No balance, no limit, no
// end date (the maintainer, 2026-10-24: "you say left of 200, how do you know that it's 200?": the Console has them).
// Pure: apicredit.mjs reads and writes it.
export type Session = { at: string; usd: number }
export type Credit = { since: string; spent: number; sessions: Session[]; used_up_at?: string }
const KEPT_MS = 8 * 24 * 3600 * 1000                 // the week starts at most 7 days back

const num = (v: unknown, or: number) => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : or)
const text = (v: unknown, or: string) => (typeof v === 'string' && v ? v : or)

// The record as the file says it, each part checked; what is missing is the start
export function parse(json: unknown): Credit {
  const o = json && typeof json === 'object' && !Array.isArray(json) ? json as Record<string, unknown> : {}
  const used = typeof o.used_up_at === 'string' && o.used_up_at ? { used_up_at: o.used_up_at } : {}
  const list = Array.isArray(o.sessions) ? o.sessions : []
  const sessions = list.filter((e): e is Session => !!e && typeof e.at === 'string' && typeof e.usd === 'number' && e.usd >= 0)
    .map((e) => ({ at: e.at, usd: e.usd }))
  return { since: text(o.since, ''), spent: num(o.spent, 0), sessions, ...used }
}

// The switch went on at <now>: the spent dollars stay, "used up" goes
export const turnedOn = (c: Credit, now: string): Credit => ({ since: now, spent: c.spent, sessions: c.sessions })

// A keyed session cost <usd> more at <at> (cents kept: 0.1 + 0.2 shows as 0.3); sessions older than 8 days go
export function plus(c: Credit, usd: number, at: string): Credit {
  const old = Date.parse(at) - KEPT_MS
  const sessions = [...c.sessions, { at, usd: num(usd, 0) }].filter((e) => Date.parse(e.at) >= old)
  return { ...c, spent: Math.round((c.spent + num(usd, 0)) * 1e6) / 1e6, sessions }
}

// The credit ran out at <at>
export const usedUp = (c: Credit, at: string): Credit => ({ ...c, used_up_at: at })
