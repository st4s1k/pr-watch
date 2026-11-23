// The comments of someone else on a PR that wait for an answer, from GraphQL's pullRequest (ci.ts's PR_QUERY): a review
// thread, a conversation comment, a review that asks for changes or has text. Left out: the PR author's own, a bot's,
// a hidden one, a resolved thread, PR Watch's own posts, one the author answered, a review that is pending, dismissed
// or replaced by the same person's later one, and a review's text of a few words (the same limits as PR Watch's, in
// crates/features/pr/src/conversation.rs). Pure.
import type { PrSay } from '../model.ts'

type Raw = Record<string, any>    // GitHub's JSON, read defensively

const FEW: Record<string, number> = { COMMENTED: 4, APPROVED: 8 }        // a review's text this short or shorter is no say
const SHOWN = 160
const nodes = (x: Raw | undefined): Raw[] => x?.nodes || []
const login = (n: Raw | undefined) => String(n?.author?.login || '')
const squash = (text: unknown) => String(text || '').replace(/\s+/g, ' ').trim().slice(0, SHOWN)
// Someone else's, and said by a person: not the PR author's, not a bot's, not hidden, not PR Watch's mark
const person = (n: Raw, me: string) => Boolean(login(n)) && login(n) !== me && n.author?.__typename !== 'Bot' && !login(n).endsWith('[bot]') &&
  !n.isMinimized && !String(n.body || '').includes('<!-- pr-watch:')

export function prSays(p: Raw): PrSay[] {
  const me = login({ author: p.author })
  const mine = nodes(p.comments).filter((c) => login(c) === me).map((c) => String(c.createdAt || ''))
  const after = (at: string) => mine.some((m) => m > at)               // the author wrote in the conversation since
  const out: PrSay[] = []
  for (const t of nodes(p.reviewThreads)) {
    const last = nodes(t.comments).at(-1)
    if (t.isResolved || !last || !person(last, me)) continue            // the last word decides: a reply of the author's answers it
    const line = t.line ?? t.originalLine
    out.push({ key: last.id, id: t.id, kind: 'thread', by: login(last), where: String(t.path || '') + (t.path && line ? ':' + line : ''),
      text: squash(last.body), url: String(last.url || '') })
  }
  for (const c of nodes(p.comments)) {
    if (person(c, me) && !after(String(c.createdAt || ''))) out.push({ key: c.id, id: c.id, kind: 'comment', by: login(c), where: '', text: squash(c.body), url: String(c.url || '') })
  }
  const reviews = nodes(p.reviews)
  reviews.forEach((r, i) => {
    const state = String(r.state)
    const at = String(r.submittedAt || '')
    const words = String(r.body || '').split(/\s+/).filter(Boolean).length
    const asks = state === 'CHANGES_REQUESTED'
    if (!person(r, me) || !(asks || (state in FEW && words > FEW[state]!)) || after(at)) return
    if (reviews.slice(i + 1).some((x) => login(x) === login(r) && ['APPROVED', 'CHANGES_REQUESTED', 'DISMISSED'].includes(String(x.state)))) return   // replaced
    out.push({ key: r.id, id: r.id, kind: asks ? 'changes' : 'review', by: login(r), where: '', text: squash(r.body), url: String(r.url || '') })
  })
  return out
}
