// A merged PR of the story, told to the session (the maintainer, 2026-10-07: "ticketboard should notify session when a
// PR is merged"): a PR this module saw open that a later read shows merged goes to Claude as the plugin's message, a
// turn of its own once the session is idle. The first read only learns what is open, so a reload or a pick announces
// no old merge. Sent from this file's own timer, because a read can run inside /ticketboard's command hook.
import type { On } from 'claude-code'
import type { Data } from './model.ts'
import { board } from './state.ts'
import { message } from './text.ts'
import { TICK_MS } from './timing.ts'

// The PRs open now (by URL), and a notice for each PR that was open before and is merged now. Pure.
export function merges(open: ReadonlySet<string>, data: Data | null): { open: Set<string>; said: string[] } {
  if (!data || !data.ok) return { open: new Set(open), said: [] }
  const now = new Set<string>()
  const said: string[] = []
  for (const s of data.subtasks) {
    for (const p of s.prs) {
      if (p.state === 'OPEN') now.add(p.url)
      if (p.state !== 'MERGED' || !open.has(p.url)) continue
      const repo = p.url.split('/').slice(-3, -2)[0] || ''
      const waited = [...new Set(data.subtasks.filter((x) => new RegExp('#' + p.number + '\\b').test(x.waits)).map((x) => x.key))]
      said.push(`PR #${p.number} in ${repo} (${s.key}: ${p.title}) is merged into ${p.base}.` +
        (waited.length ? ' ' + waited.join(', ') + ' waited for it.' : ''))
    }
  }
  return { open: now, said: [...new Set(said)] }
}

export function registerMerges(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    let seen: Data | null = null
    let open = new Set<string>()
    $.clock.every(TICK_MS, async () => {
      if (board.data === seen || board.away) return     // away: a session that only looks at the story is not told
      seen = board.data
      const found = merges(open, seen)
      open = found.open
      for (const text of found.said) {
        try {
          const r = await $.prompt.submit({ text })
          if (r && r.drop) $.ui.toast('Claude did not get the notice "' + text + '" (' + r.drop + ').')
        } catch (err) {
          $.ui.toast('Claude did not get the notice "' + text + '" (' + message(err) + ').')
        }
      }
    })
    return next(e)
  })
}
