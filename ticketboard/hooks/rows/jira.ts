// The Jira card in two parts, each under its heading: what others changed since "mark read" (else since the story's
// last Jira sync), one line each with who and when, the newest last; then the tickets with their status and assignee,
// the closed ones folded into one line. Every key opens it on Jira. And the Slack card: the thread links in the
// story's notes. Pure.
import type { Jira, SlackLink } from '../model.ts'
import { blank, fit, label, link, pad, spread, T, widthOf, type Row, type Seg } from './text.ts'

const NEWS_SHOWN = 8

export function jiraRows(jira: Jira | null | undefined, w: number, storyKey = ''): Row[] {
  if (!jira) return []
  if (!jira.ok) return [{ key: 'jira-h', segs: spread([label('JIRA', 10)], [T(fit(jira.why || 'not read', w - 12), { d: true })], w) }]
  const n = jira.new || 0
  const head = 'JIRA' + (storyKey ? ' · ' + storyKey : '')
  const right: Seg[] = n ? [T(`${n} new`, { c: 'amber' }), T('   '), { btn: { key: 'jira-seen', label: 'mark read', press: 'jira-seen', plain: true } }]
    : [T('nothing new', { d: true })]
  const rows: Row[] = [{ key: 'jira-h', segs: spread([label(head, head.length)], right, w) }]
  const sub = (key: string, text: string): Row => ({ key, segs: [T('  '), T(text, { d: true })] })
  const shown = (jira.events || []).slice(-NEWS_SHOWN)
  const keyW = Math.max(9, ...jira.tickets.map((t) => t.key.length + 2), ...shown.map((e) => e.key.length + 2))
  const gap = (k: string) => T(' '.repeat(Math.max(1, keyW - k.length)))
  if (n) {
    rows.push(sub('jira-new-h', 'NEW SINCE YOU LAST LOOKED'))
    if (n > shown.length) rows.push({ key: 'jira-earlier', segs: [T('  '), T(`+${n - shown.length} earlier`, { d: true })] })
    const whoW = Math.min(18, Math.max(...shown.map((e) => e.who.length)))
    const atW = Math.max(...shown.map((e) => e.at.length))
    const whatW = Math.max(8, w - 2 - keyW - 2 - whoW - 2 - atW)
    shown.forEach((e, i) => rows.push({
      key: 'jira-ev-' + i,
      segs: [T('  '), link('jira-ev-' + i, e.key, e.url), gap(e.key), T(pad(e.what, whatW)), T('  '),
        T(pad(e.who, whoW), { d: true }), T('  '), T(e.at.padStart(atW), { d: true })],
    }))
    rows.push(blank('jira-g'))
  }
  rows.push(sub('jira-t-h', 'TICKETS'))
  const open = jira.tickets.filter((t) => !t.closed || t.rel === 'story')
  const closed = jira.tickets.filter((t) => t.closed && t.rel !== 'story')
  const statusW = Math.min(16, Math.max(0, ...open.map((t) => t.status.length)) + 2)
  for (const t of open) {
    const left: Seg[] = [T('  '), link('jira-' + t.key, t.key, t.url), gap(t.key), T(pad(t.rel, 9), { d: true }),
      T(pad(t.status, statusW), t.status.toLowerCase() === 'blocked' ? { c: 'amber' } : {})]
    rows.push({ key: 'jira-t-' + t.key, segs: [...left, T(fit(t.assignee || 'nobody', w - widthOf(left)), t.assignee === 'you' ? {} : { d: true })] })
  }
  if (closed.length) {
    // "3 closed" in the relation and status columns, then their keys as links, as many as fit
    const segs: Seg[] = [T('  '), T(' '.repeat(keyW)), T(pad(closed.length + ' closed', 9 + statusW), { d: true })]
    let used = widthOf(segs)
    for (let i = 0; i < closed.length; i++) {
      const t = closed[i]!
      const more = closed.length - i - 1
      if (used + t.key.length + (i ? 2 : 0) + (more ? 4 : 0) > w) {
        segs.push(T(` +${closed.length - i}`, { d: true }))
        break
      }
      if (i) segs.push(T('  '))
      segs.push(link('jira-' + t.key, t.key, t.url))
      used += t.key.length + (i ? 2 : 0)
    }
    rows.push({ key: 'jira-closed', segs })
  }
  return rows
}

// The Slack card: the thread links found in the story's notes, each with its file; no Slack access to read replies yet
export function slackRows(links: SlackLink[], w: number): Row[] {
  if (!links.length) return []
  const rows: Row[] = [{ key: 'slack-h', segs: spread([label('SLACK', 10)], [T('links in the story notes · replies not read', { d: true })], w) }]
  links.forEach((l, i) => {
    const file = '  ' + l.file
    rows.push({ key: 'slack-' + i, segs: spread([link('slack-' + i, 'thread', l.url), T('  '), T(fit(l.what || 'no words beside it', w - 10 - file.length), {})], [T(file, { d: true })], w) })
  })
  return rows
}
