// What the board tells the session, as the plugin's message: one message once the session is idle, or, while a turn runs,
// the news held until the end of its next step of tools (hidden context, classic.PostToolBatch) or the turn's end
// (2026-11-19, board-prompt-stale: Claude Code queues a prompt until idle, so a long turn held news that was stale when
// it arrived). The program decides what is news (news.rs, the board's `news`); this file keeps the keys told and sends.
// The CI part is built from the board as it is when sent, and a CI key is marked told when it is sent:
// - a merged PR of the story (the maintainer, 2026-10-07: "ticketboard should notify session when a PR is merged"): a
//   PR seen open that a later read shows merged;
// - a linked ticket's new status (2026-10-13: "any change in status of those tickets, even if they're not mine, should
//   notify the session", then "the ticket workflow can update statuses of the tickets it works on, I'm interested in
//   tickets that are dependencies"): a ticket the story or a subtask links to in Jira, seen with one status and read
//   later with another. The story and its subtasks are not told;
// - a linked ticket's PR, in any repo (ABC-4766-pricing, 2026-10-13: a blocker's code merges in another team's repo and
//   its deploy puts it in dev, while its Jira status says so late or never): one that opens, merges or closes, and a
//   merged one's deploy run on its base that ends green or red.
// - a new comment that waits for an answer, on the story's PRs or in Jira (2026-11-05): the first read of a session tells
//   the open ones once, a reload with its store only the new ones.
// - a required check of the story's open PRs that turns red, green or skipped on a head, and a merged PR's deploy run on
//   its base that ends (2026-11-05): once each, the first read of a session tells only the red ones.
// The first read of the merges and the linked tickets only learns, so a reload or a pick tells nothing old. Sent from this file's own timer, because a read
// can run inside /ticketboard's command hook.
import type { EngineInterface, On } from 'claude-code'
import type { BoardData, Data, Jira, LinkedPr, NewsItem } from './model.ts'
import { renameFirst, renameWaits } from './rename.ts'
import { board, jira, wire } from './state.ts'
import { message } from './text.ts'
import { TICK_MS } from './timing.ts'

const MOST = 8              // lines in one message; the rest are counted
const KEPT = 500            // keys kept per session

// The message for the news items not told yet, and the keys told after it. `told` null: no store yet, so the loud items
// are told once and the quiet ones only learned. Null items (nothing read, or PR Watch's own session) give `told` back as
// it was. `head` is the message's first line for a count of lines. Pure.
export function unsaid(items: NewsItem[] | null, told: readonly string[] | null, head: (n: number) => string): { text: string; told: string[] | null } {
  if (!items) return { text: '', told: told && [...told] }
  const known = new Set(told || [])
  const once = new Set<string>()
  const fresh = items.filter((i) => !known.has(i.key) && !once.has(i.key) && once.add(i.key))
  const lines = fresh.filter((i) => told !== null || !i.quiet)        // the first read tells the loud ones only
  if (told && !fresh.length) return { text: '', told: [...told] }
  const more = lines.length - MOST
  const text = !lines.length ? '' : [head(lines.length), ...lines.slice(0, MOST).map((i) => '- ' + i.line), ...(more > 0 ? [`and ${more} more.`] : [])].join('\n')
  return { text, told: [...(told || []), ...fresh.map((i) => i.key)].slice(-KEPT) }
}

// The merges to tell and the PRs open now. A merged PR is told only when it was open at the last read (`open`), so the
// first read tells none of the old ones. A board that was not read (null) keeps `open`, so a merge after it is still told.
// Pure.
export function mergesTold(open: ReadonlySet<string>, news: BoardData['news'] | null): { said: string[]; open: ReadonlySet<string> } {
  if (!news) return { said: [], open }
  return { said: news.merged.filter((m) => open.has(m.key)).map((m) => m.line), open: new Set(news.open) }
}

const ciHead = (n: number) => (n === 1 ? 'CI news:' : `CI news, ${n} lines:`)
const commentHead = (n: number) => (n === 1 ? 'A new comment to answer:' : `${n} new comments to answer:`)

// The linked tickets' statuses and their PRs' states (ticket key → PR URL → state), for the story they were read for
export type Known = { story: string; status: Map<string, string>; prs: Map<string, Map<string, string>> }

const MERGED = ['merged', 'deploying', 'deployed', 'deploy failed']

// What a PR did between two reads, in a few words; '' when nothing to tell (merged → deploying). Pure.
export function prNews(was: string | undefined, pr: LinkedPr): string {
  if (was === pr.state) return ''
  const merged = MERGED.includes(pr.state) && !MERGED.includes(was || '') ? 'is merged into ' + pr.base : ''
  const deploy = pr.state === 'deployed' ? `its deploy run on ${pr.base} ended green`
    : pr.state === 'deploy failed' ? `its deploy run on ${pr.base} failed: ${pr.run}` : ''
  if (merged || deploy) return [merged, deploy].filter(Boolean).join(', and ')
  return pr.state === 'open' ? (was ? 'is open again' : 'is a new PR, open') : pr.state === 'closed' ? 'is closed without merging' : ''
}

// The linked tickets' statuses and PRs now, and a notice for each status or PR seen before that changed; who moved a
// status when the card's news says. Another story's card, and a ticket's first PRs, only learn; a ticket whose PRs
// GitHub did not answer keeps what was known. Pure.
export function moves(known: Known, card: Jira | null): { known: Known; said: string[] } {
  if (!card || !card.ok || !card.story) return { known, said: [] }
  const same = card.story === known.story
  const status = new Map<string, string>()
  const prs = new Map<string, Map<string, string>>()
  const said: string[] = []
  for (const t of card.tickets) {
    if (t.rel !== 'linked') continue
    const link = ` ${t.via || card.story} links ${t.key} as "${t.how || 'linked'}".`
    status.set(t.key, t.status)
    const was = same ? known.status.get(t.key) : undefined
    if (was !== undefined && was !== t.status) {
      const by = card.events.filter((e) => e.key === t.key && e.what.startsWith('status: ') && e.what.endsWith('→ ' + t.status)).at(-1)
      said.push(`${t.key}${t.summary ? ' (' + t.summary + ')' : ''} moved from ${was} to ${t.status}${by ? ', by ' + by.who : ''}.` + link)
    }
    const before = same ? known.prs.get(t.key) : undefined
    if (!t.prs) {
      if (before) prs.set(t.key, before)
      continue
    }
    prs.set(t.key, new Map(t.prs.map((p) => [p.url, p.state])))
    for (const p of before ? t.prs : []) {
      const news = prNews(before!.get(p.url), p)
      if (news) said.push(`${t.key}'s PR #${p.number} in ${p.repo} (${p.title}) ${news}.` + link)
    }
  }
  return { known: { story: card.story, status, prs }, said }
}

// The keys a story's news was told under: the story and the repo, so a /clear or a resume (a new session id) tells nothing
// again (2026-11-08). A list $.store kept under the session id before this moves over once.
export const storeKey = (data: Data | null) => (data && data.ok && data.repo ? data.story.key + ':' + data.repo : '')

async function tell($: EngineInterface, text: string) {
  try {
    await renameFirst($)                               // the name goes first (the maintainer, 2026-11-08: "the rename should always be the utmost first operation executed")
    const r = await $.prompt.submit({ text })
    if (r && r.drop) $.ui.toast('Claude did not get the notice "' + text + '" (' + r.drop + ').')
  } catch (err) {
    $.ui.toast('Claude did not get the notice "' + text + '" (' + message(err) + ').')
  }
}

// The list kept under `what + story key`; else the one the session id had (moved over, so nothing is told twice); else none
async function kept($: EngineInterface, what: string, id: string): Promise<string[] | null> {
  const list = async (key: string) => {
    const saved = await $.store.get(key).catch(() => null)
    return Array.isArray(saved) ? saved.map(String) : null
  }
  const own = await list(what + id)
  const session = board.data && board.data.me ? board.data.me.sessionId : ''
  const old = own || !session ? null : await list(what + session)
  if (old) await $.store.set(what + id, old).catch(() => {})
  return own || old
}

// The program's news of a board that was read; none while it is not, or while an older program (before its setup) gives none
const newsOf = (data: Data | null) => (data && data.ok && data.news) || null

// The comments to tell: the story's PRs' (the board's news), then the Jira ones (the card's, when it is this story's card).
// Null when the program gives none to tell (nothing read, or PR Watch's own session).
export function comments(data: Data | null, card: Jira | null): NewsItem[] | null {
  const news = newsOf(data)
  if (!data || !data.ok || !news || !news.comments) return null
  const own = card && card.ok && card.story === data.story.key ? card.comments || [] : []
  return [...news.comments, ...own]
}

export function registerNotices(on: On) {
  const running = new Set<string>()                  // the turns that run (turn.start .. turn.complete): turn.start does not say whose it is, turn.complete does not need to
  let held: string[] = []                            // the news built and not sent yet
  let drain = (): string => ''                         // set by the session's start: the held news plus the CI news as the board is now
  on('turn.start', async (_, ev, go) => {
    running.add(ev.turnId)
    return go(ev)
  })
  on('turn.step', async function* (_, ev, go) {
    if (ev.agentId) running.delete(ev.turnId)        // a step with an agentId shows that turn is a subagent's: it never holds the main session's news
    return yield* go(ev)
  })
  on('turn.complete', async (_, ev, go) => {
    const r = await go(ev)
    running.delete(ev.turnId)                        // a subagent's turn leaves only its own id
    return r
  })
  on('classic.PostToolBatch', async (_, ev, go) => {
    const r = await go(ev)
    if (ev.agent_id || board.away || board.picking || renameWaits()) return r
    const text = drain()
    if (!text) return r
    return { ...r, additionalContext: [...(r.additionalContext || []), "The ticketboard plugin's news:\n" + text] }
  })
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    let seen: Data | null = null
    let open: ReadonlySet<string> = new Set()
    let card: Jira | null = null
    let known: Known = { story: '', status: new Map(), prs: new Map() }
    let told: string[] | null = null                   // the comments told about this story, from $.store comments:<story>:<repo>
    let seenCi: string[] | null = null                 // the CI news told about it, from $.store ci:<story>:<repo>
    let loaded = ''                                    // the story whose lists those are
    let heard: [Data | null, Jira | null] = [null, null]
    let hearing = false
    // The held news plus the CI news as the board is now, held emptied; '' when none. Synchronous, so the timer and the
    // hook cannot both send it
    drain = (): string => {
      const id = storeKey(board.data)
      if (id && loaded === id) {
        const ci = unsaid(newsOf(board.data)?.ci ?? null, seenCi, ciHead)
        if (ci.told && ci.told.length !== seenCi?.length) void $.store.set('ci:' + id, ci.told).catch(() => {})
        seenCi = ci.told
        if (ci.text) held.push(ci.text)
      }
      const text = held.join('\n\n')
      held = []
      return text
    }
    wire.tell = async (text) => { held.push(text) }    // checks.ts tells through it: with the next message
    $.clock.every(TICK_MS, async () => {
      if (board.away) return                           // a session that only looks at the story is not told
      if (board.picking) return                        // a pick under way names the session first
      if (board.data !== seen) {
        seen = board.data
        const found = mergesTold(open, newsOf(seen))
        held.push(...found.said)
        open = found.open
      }
      if (jira.last !== card) {
        card = jira.last
        const found = moves(known, card)
        known = found.known
        held.push(...found.said)
      }
      const id = storeKey(board.data)
      if (id && !hearing && (loaded !== id || board.data !== heard[0] || jira.last !== heard[1])) {
        hearing = true                                 // a tick comes every second; the store is read once, then this runs alone
        try {
          if (loaded !== id) {
            told = await kept($, 'comments:', id)
            seenCi = await kept($, 'ci:', id)
            loaded = id
          }
          heard = [board.data, jira.last]
          const found = unsaid(comments(board.data, jira.last), told, commentHead)
          if (found.told && found.told.length !== told?.length) await $.store.set('comments:' + id, found.told).catch(() => {})
          told = found.told
          if (found.text) held.push(found.text)
        } finally {
          hearing = false
        }
      }
      if (running.size === 0) {
        const text = drain()
        if (text) await tell($, text)
      }
    })
    return next(e)
  })
}
