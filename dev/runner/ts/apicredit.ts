// The API credit's record (state/api-credit.json; the maintainer, 2026-10-24: "Add an API credit switch"): the dollars
// spent on the key since the switch went on, the sum of each keyed session's total_cost_usd, the limit and the end date,
// both editable in the file. Pure: apicredit.mjs reads and writes it.
export type Credit = { since: string; limit: number; ends: string; spent: number; used_up_at?: string }

export const LIMIT = 200                      // the Console credit, in dollars
export const ENDS = '2026-11-25'              // when it expires

const num = (v: unknown, or: number) => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : or)
const text = (v: unknown, or: string) => (typeof v === 'string' && v ? v : or)

// The record as the file says it, each part checked; what is missing is the start
export function parse(json: unknown): Credit {
  const o = json && typeof json === 'object' && !Array.isArray(json) ? json as Record<string, unknown> : {}
  const used = typeof o.used_up_at === 'string' && o.used_up_at ? { used_up_at: o.used_up_at } : {}
  return { since: text(o.since, ''), limit: num(o.limit, LIMIT), ends: text(o.ends, ENDS), spent: num(o.spent, 0), ...used }
}

// The switch went on at <now>: the spent dollars and the editable limit and date stay, "used up" goes
export const turnedOn = (c: Credit, now: string): Credit => ({ since: now, limit: c.limit, ends: c.ends, spent: c.spent })

// A keyed session cost <usd> more (cents kept: 0.1 + 0.2 shows as 0.3)
export const plus = (c: Credit, usd: number): Credit => ({ ...c, spent: Math.round((c.spent + num(usd, 0)) * 1e6) / 1e6 })

// The credit ran out at <at>
export const usedUp = (c: Credit, at: string): Credit => ({ ...c, used_up_at: at })
