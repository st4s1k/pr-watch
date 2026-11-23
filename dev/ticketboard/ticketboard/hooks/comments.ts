// The comments that wait for an answer, told to the session as the plugin's message (the maintainer, 2026-11-05: "update
// ticketboard to notify chat when there's a new comment to be addressed asap instead of me asking you"): on an open PR of
// the story a review thread, a conversation comment, a review that asks for changes or has text (reader/says.ts decides
// which), and in Jira a comment by someone else on the story or a subtask (the card's events). Once per comment: the keys
// told are kept in $.store per session (notices.ts). A session named plan- or build- is PR Watch's own; PR Watch's fix
// session answers there (DECISIONS.md: each PR gets a fix session of its own), so it is told nothing. Pure.
import type { Data, Jira, PrSay } from './model.ts'

const MOST = 8              // comments in one message; the rest are counted
const KEPT = 500            // keys kept per session

const LABEL: Record<PrSay['kind'], string> = { thread: 'review thread', comment: 'conversation comment', review: 'review', changes: 'review asking for changes' }

type Item = { key: string; line: string }

function prItems(data: Data & { ok: true }): Item[] {
  const items: Item[] = []
  for (const s of data.subtasks) {
    for (const p of s.prs) {
      if (p.state !== 'OPEN') continue                                  // a merged PR is told by notices.ts
      const repo = p.url.split('/').slice(-3, -2)[0] || ''
      for (const c of p.said || []) {
        const word = c.kind === 'thread' ? 'thread' : c.kind === 'comment' ? 'comment' : 'review'
        items.push({ key: c.key, line: `PR #${p.number} in ${repo} (${s.key}: ${p.title}): ${LABEL[c.kind]} by ${c.by}` +
          (c.where ? ' on ' + c.where : '') + (c.text ? `: "${c.text}"` : '') + ` (${word} ${c.id}, ${c.url})` })
      }
    }
  }
  return items
}

// Jira comments are read already: the card's events, by someone else (the reader leaves out "you"), on the story or a subtask
function jiraItems(data: Data & { ok: true }, card: Jira | null): Item[] {
  if (!card || !card.ok || card.story !== data.story.key) return []
  const own = new Map(card.tickets.filter((t) => t.rel !== 'linked').map((t) => [t.key, t.summary || '']))
  return card.events.filter((e) => e.kind === 'comment' && e.who !== 'you' && own.has(e.key)).map((e) => {
    const id = /focusedCommentId=(\w+)/.exec(e.url)?.[1] || e.at
    const summary = own.get(e.key)
    return { key: `jira:${e.key}:${id}`, line: `${e.key}${summary ? ' (' + summary + ')' : ''}: Jira comment by ${e.who}: "${e.what.replace(/^comment: /, '')}" (comment ${id}, ${e.url})` }
  })
}

// The message for the comments not told yet, and the keys told after it. `told` null: no store yet, so every open
// comment is new, once. `told` comes back as it was when there is nothing to learn (not a board, or PR Watch's own session).
export function commentNews(data: Data | null, card: Jira | null, told: readonly string[] | null): { text: string; told: string[] | null } {
  if (!data || !data.ok || /^(plan|build)-/.test(data.me?.name || '')) return { text: '', told: told && [...told] }
  const known = new Set(told || [])
  const seen = new Set<string>()
  const fresh = [...prItems(data), ...jiraItems(data, card)].filter((i) => !known.has(i.key) && !seen.has(i.key) && seen.add(i.key))
  if (told && !fresh.length) return { text: '', told: [...told] }
  const more = fresh.length - MOST
  const text = !fresh.length ? '' : [fresh.length === 1 ? 'A new comment to answer:' : `${fresh.length} new comments to answer:`,
    ...fresh.slice(0, MOST).map((i) => '- ' + i.line), ...(more > 0 ? [`and ${more} more.`] : [])].join('\n')
  return { text, told: [...(told || []), ...fresh.map((i) => i.key)].slice(-KEPT) }
}
