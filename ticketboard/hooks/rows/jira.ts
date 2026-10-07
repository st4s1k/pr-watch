// The Jira card in two parts, each under its heading: what others changed since "mark read" (else since the story's
// last Jira sync), one line each with who and when, the newest last; then the tickets with their status and assignee,
// the closed ones folded into one line. Every key opens it on Jira. And the Slack card: the thread links in the
// story's notes. Pure.
import type { Jira, JiraTicket, SlackLink } from '../model.ts'
import { blank, fit, label, link, pad, spread, T, widthOf, type Row, type Seg } from './text.ts'

const NEWS_SHOWN = 8

export function jiraRows(jira: Jira | null | undefined, w: number, storyKey = ''): Row[] {
  if (!jira) return []
  if (!jira.ok) return [{ key: 'jira-h', segs: spread([label('Jira', 10)], [T(fit(jira.why || 'not read', w - 12), { d: true })], w) }]
  const n = jira.new || 0
  const head = 'Jira' + (storyKey ? ' · ' + storyKey : '')
  const right: Seg[] = n ? [T(`${n} new`, { c: 'amber' }), T('   '), { btn: { key: 'jira-seen', label: 'Mark read', press: 'jira-seen', plain: true } }]
    : [T('nothing new', { d: true })]
  const rows: Row[] = [{ key: 'jira-h', segs: spread([label(head, head.length)], right, w) }]
  const sub = (key: string, text: string): Row => ({ key, segs: [T('  '), T(text, { d: true })] })
  const shown = (jira.events || []).slice(-NEWS_SHOWN)
  const keyW = Math.max(9, ...jira.tickets.map((t) => t.key.length + 2), ...shown.map((e) => e.key.length + 2))
  const gap = (k: string) => T(' '.repeat(Math.max(1, keyW - k.length)))
  if (n) {
    rows.push(sub('jira-new-h', 'New since you last looked'))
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
  rows.push(sub('jira-t-h', 'Tickets'))
  rows.push(...ticketTree(jira.tickets, w))
  return rows
}

// The tickets as a tree (the maintainer, 2026-10-07: "would like to see tickets and subtasks displayed in a tree"): the
// story; its open subtasks, each with the tickets it links; its closed subtasks folded into one line; then the tickets
// the story links, each after Jira's own word for the link ("implements JS-18", "blocked by API-3326"). Each line: the
// key (a link to Jira), then status and assignee in one column for the whole tree.
type Branch = { lead: string; how: string; t?: JiraTicket; closed?: JiraTicket[] }
function ticketTree(tickets: JiraTicket[], w: number): Row[] {
  const story = tickets.find((t) => t.rel === 'story')
  const subs = tickets.filter((t) => t.rel === 'subtask')
  const open = subs.filter((t) => !t.closed)
  const closed = subs.filter((t) => t.closed)
  const links = tickets.filter((t) => t.rel === 'linked')
  const parent = (t: JiraTicket) => (open.some((s) => s.key === t.via) ? t.via : '')    // under an open subtask, else the story
  const kids = [...open.map((t) => ({ t, closed: undefined, how: '', under: links.filter((l) => parent(l) === t.key) })),
    ...(closed.length ? [{ t: undefined, closed, how: '', under: [] as JiraTicket[] }] : []),
    ...links.filter((l) => !parent(l)).map((t) => ({ t, closed: undefined, how: t.how || 'linked', under: [] as JiraTicket[] }))]
  const lines: Branch[] = story ? [{ lead: '', how: '', t: story }] : []
  kids.forEach((k, i) => {
    const last = i === kids.length - 1
    lines.push({ lead: story ? (last ? '╰─ ' : '├─ ') : '', how: k.how, t: k.t, closed: k.closed })
    k.under.forEach((t, n) => lines.push({ lead: (last ? '   ' : '│  ') + (n === k.under.length - 1 ? '╰─ ' : '├─ '), how: t.how || 'linked', t }))
  })
  const head = (b: Branch): Seg[] => [T('  ' + b.lead, { d: true }), ...(b.how ? [T(fit(b.how, 16) + '  ', { d: true })] : []),
    ...(b.t ? [link('jira-' + b.t.key, b.t.key, b.t.url), ...(b.t.rel === 'story' ? [T('  story', { d: true })] : [])]
      : [T((b.closed || []).length + ' closed', { d: true })])]
  const col = Math.min(w - 12, Math.max(...lines.map((b) => widthOf(head(b)))) + 2)       // where status starts
  const statusW = Math.min(16, Math.max(0, ...tickets.filter((t) => !t.closed || t.rel !== 'subtask').map((t) => t.status.length)) + 2)
  return lines.map((b): Row => {
    const left = head(b)
    const segs: Seg[] = [...left, T(' '.repeat(Math.max(1, col - widthOf(left))))]
    const room = w - widthOf(segs)
    if (b.t) {
      const status = pad(b.t.status, Math.min(statusW, room))
      segs.push(T(status, b.t.status.toLowerCase() === 'blocked' ? { c: 'amber' } : {}),
        T(fit(b.t.assignee || 'nobody', room - status.length), b.t.assignee === 'you' ? {} : { d: true }))
      return { key: 'jira-t-' + b.t.key, segs }
    }
    // the closed subtasks' keys as links, as many as fit
    const keys = b.closed || []
    let used = 0
    for (let i = 0; i < keys.length; i++) {
      const t = keys[i]!
      if (used + t.key.length + (i ? 2 : 0) + (i < keys.length - 1 ? 4 : 0) > room) {
        segs.push(T(` +${keys.length - i}`, { d: true }))
        break
      }
      if (i) segs.push(T('  '))
      segs.push(link('jira-' + t.key, t.key, t.url))
      used += t.key.length + (i ? 2 : 0)
    }
    return { key: 'jira-closed', segs }
  })
}

// The Slack card: the thread links found in the story's notes, each with its file; no Slack access to read replies yet
export function slackRows(links: SlackLink[], w: number): Row[] {
  if (!links.length) return []
  const rows: Row[] = [{ key: 'slack-h', segs: spread([label('Slack', 10)], [T('Links from the story\'s notes. The board does not read replies.', { d: true })], w) }]
  links.forEach((l, i) => {
    const file = '  ' + l.file
    rows.push({ key: 'slack-' + i, segs: spread([link('slack-' + i, 'Open thread', l.url), T('  '), T(fit(l.what || 'No words beside the link', w - 15 - file.length), {})], [T(file, { d: true })], w) })
  })
  return rows
}
