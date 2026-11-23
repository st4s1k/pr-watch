// The checks WORK.md declares (reader/checks.ts: "Check: AC 5 waits on 404 from <url>, <url>"), run at the board's pace
// (backoff.ts): 2 min after a change or a press, then 4, 8, then every 15 min while no code changes; a changed code is a
// change for every reader and sets them all back. A plain GET of each URL, no credentials, its status code kept in $.store for this session, so a reload or a resume
// compares with the last code read. A code that changed goes to Claude as the plugin's message (notices.ts's), with
// what the check gates and how many of its URLs answer the code it waits on. A URL that did not answer (a timeout, off
// the VPN) is no change, and a URL's first code only learns. The acceptance card shows each check.
import type { On } from 'claude-code'
import type { UrlCheck } from './model.ts'
import { makeFacts } from './reader/real.ts'
import { pool } from './reader/words.ts'
import { board, checks, observe, pace, sessionOf, wire } from './state.ts'
import { TICK_MS } from './timing.ts'

// A notice for each check with a URL whose code changed from one read before. Pure.
export function checkNews(list: UrlCheck[], before: Record<string, string>, now: Record<string, string>): string[] {
  const said: string[] = []
  for (const c of list) {
    const moved = c.urls.filter((u) => before[u] && now[u] && before[u] !== now[u])
    if (!moved.length) continue
    const there = c.urls.filter((u) => now[u] === c.want).length
    said.push(`WORK.md's check for ${c.what}: ` + moved.map((u) => `${u} answered ${before[u]}, now ${now[u]}`).join('; ') +
      `. ${there} of ${c.urls.length} answer ${c.want}` + (there === c.urls.length ? ': the check is met.' : '.'))
  }
  return said
}

// Whether a read moved a code: a URL that had one and answers another. A first code only learns, no answer is no change. Pure.
export const codesChanged = (before: Record<string, string>, now: Record<string, string>): boolean => Object.keys(now).some((u) => before[u] && now[u] && before[u] !== now[u])

export function registerChecks(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const result = await next(e)
    if (!board.service) return result
    let loaded = ''                                    // the session whose codes $.store gave
    let asked = ''                                     // the URLs last read; when next is pace.urlsDue
    $.clock.every(TICK_MS, async () => {
      const data = board.data
      const id = sessionOf()
      if (checks.running || !board.active || pace.paused || board.away || !data || !data.ok || !id) return   // away: a session that only looks
      const list = data.checks || []
      const urls = [...new Set(list.flatMap((c) => c.urls))].sort((a, b) => Number(a > b) - Number(a < b))
      const now = await $.clock.now()
      if (!urls.length || (urls.join(' ') === asked && now < pace.urlsDue)) return
      checks.running = true
      try {
        if (loaded !== id) {
          const saved = await $.store.get('checks:' + id).catch(() => null)
          checks.codes = saved && typeof saved === 'object' ? { ...(saved as Record<string, string>) } : {}
          loaded = id
        }
        const before = checks.codes
        const read = await pool(urls, 4, async (u) => [u, await makeFacts(wire.io!).httpCode(u)] as const)
        checks.codes = { ...before, ...Object.fromEntries(read.filter(([, code]) => code)) }
        asked = urls.join(' ')
        pace.urlsDue = now + pace.urls                   // the wait that ran; a quiet read below lengthens the next
        observe('urls', codesChanged(before, checks.codes), now)
        await $.store.set('checks:' + id, checks.codes).catch(() => {})
        $.ui.invalidate('ui.render')
        for (const text of checkNews(list, before, checks.codes)) await wire.tell(text)
      } finally {
        checks.running = false
      }
    })
    return result
  })
}
