// The CI news told to the session as the plugin's message (the maintainer, 2026-11-05, through the story's own session:
// "need stale main notification CI status change basically for ticketboard, cause tests can fail as well"): a required
// check of an open PR of the story that turns red, green or skipped on a head, and a merged PR's deploy run on its base
// that ends green or failed. Required is GitHub's own flag, never a name list. Once per check per head and per state:
// the keys told are kept in $.store per session (notices.ts). `Stale main` (a status) adds main's sha7 from its words,
// so each move of main is told once; `stale-main` (a job) is another check. Pending and cancelled are not told. A
// session named plan- or build- is PR Watch's own and is told nothing. Pure.
import type { Data, Pr, PrCheck } from './model.ts'

const MOST = 8              // lines in one message; the rest are counted
const KEPT = 500            // keys kept per session

// green: only learned on a session's first read, never told (a reload does not repeat it)
type Item = { key: string; line: string; green: boolean }

const STATE: Record<string, string> = { pass: 'green', skipping: 'skipped', fail: 'red' }
const STALE = 'Stale main'

// The sha7 of main in a Stale main status: "main moved to c275aab: ..." or "Checks run on the latest main (c275aab)"
const mainOf = (note: string) => /(?:moved to|latest main \()\s*([0-9a-f]{7,40})/i.exec(note)?.[1]?.slice(0, 7) || ''

function checkLine(lead: string, c: PrCheck, head: string, state: string, page: string): string {
  const what = `${c.name} on ${head}: ${state}`
  if (state !== 'red') return `${lead}: ${what}`
  if (c.name === STALE) return `${lead}: ${what}` + (c.note ? `, "${c.note}"` : '') + ` (${page})`    // the status links to main's run, not to the PR
  return `${lead}: ${what}` + (c.url ? ` (${c.url})` : '')
}

function items(data: Data & { ok: true }): Item[] {
  const out: Item[] = []
  for (const s of data.subtasks) {
    for (const p of s.prs) {
      const lead = `PR #${p.number} in ${p.url.split('/').slice(-3, -2)[0] || ''} (${s.key}: ${p.title})`
      if (p.state === 'OPEN') out.push(...openItems(p, lead))
      else if (p.state === 'MERGED' && (p.deploy?.state === 'deployed' || p.deploy?.state === 'deploy failed')) {
        const ok = p.deploy.state === 'deployed'
        out.push({ key: `${p.url} ${p.deploy.state}`, green: ok,
          line: `${lead} is merged into ${p.base}, and its deploy run on ${p.base} ${ok ? 'ended green' : 'failed'}` + (p.deploy.run ? ` (${p.deploy.run})` : '') })
      }
    }
  }
  return out
}

function openItems(p: Pr, lead: string): Item[] {
  const head = (p.head || '').slice(0, 7)
  if (!head) return []                                                // the checks' own commit, never the PR list's
  return (p.checks || []).filter((c) => c.required && c.bucket in STATE).map((c) => {
    const state = STATE[c.bucket]!
    const main = c.name === STALE ? mainOf(c.note) : ''
    return { key: `${p.url} ${head} ${c.name}${main ? '@' + main : ''} ${state}`, green: state !== 'red', line: checkLine(lead, c, head, state, p.url) }
  })
}

// The message for the news not told yet, and the keys told after it. `told` null: no store yet, so the red ones are told
// once and the green ones only learned. `told` comes back as it was when there is nothing to learn (not a board, GitHub
// gave no PR, or PR Watch's own session).
export function checkNews(data: Data | null, told: readonly string[] | null): { text: string; told: string[] | null } {
  if (!data || !data.ok || /^(plan|build)-/.test(data.me?.name || '')) return { text: '', told: told && [...told] }
  const seen = items(data)
  const sawPr = data.subtasks.some((s) => s.prs.some((p) => p.head || p.deploy))
  if (told === null && !sawPr) return { text: '', told: null }
  const known = new Set(told || [])
  const once = new Set<string>()
  const fresh = seen.filter((i) => !known.has(i.key) && !once.has(i.key) && once.add(i.key))
  const lines = fresh.filter((i) => told !== null || !i.green)         // the first read tells the red ones only
  if (told && !fresh.length) return { text: '', told: [...told] }
  const more = lines.length - MOST
  const text = !lines.length ? '' : [lines.length === 1 ? 'CI news:' : `CI news, ${lines.length} lines:`,
    ...lines.slice(0, MOST).map((i) => '- ' + i.line), ...(more > 0 ? [`and ${more} more.`] : [])].join('\n')
  return { text, told: [...(told || []), ...fresh.map((i) => i.key)].slice(-KEPT) }
}
