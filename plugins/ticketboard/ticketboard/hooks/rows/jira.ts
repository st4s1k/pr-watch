// The Jira card in two parts, each under its heading: what others changed since "mark read" (else since the story's
// last Jira sync), one line each with who and when, the newest last; then the tickets with their title, status and
// assignee, the closed links folded into one line. Every key opens it on Jira. With nothing new it is one line, until
// opened (the maintainer, 2026-10-08: "I want this prettier, more modern, better UI/UX"). And the Slack card: the
// thread links in the story's notes. Pure.
import type { Jira, JiraTicket, LinkedPr, SlackLink, Tone } from '../model.ts'
import { blank, fit, heading, label, link, pad, plural, spread, T, tone, widthOf, type Row, type Seg } from './text.ts'

const NEWS_SHOWN = 8

// A ticket's status in the board's colours, one meaning each on every card: red blocked, blue doing, amber waiting,
// dim closed; to do and the rest plain. Pure.
export function statusTone(t: JiraTicket): Tone | null {
  const s = t.status.toLowerCase()
  return t.closed ? 'dim' : /block/.test(s) ? 'red' : /progress|review|test|qa|develop/.test(s) ? 'blue'
    : /pending|hold|wait/.test(s) ? 'amber' : null
}

export function jiraRows(jira: Jira | null | undefined, w: number, storyKey = '', open?: boolean): Row[] {
  if (!jira) return []
  if (!jira.ok) return [{ key: 'jira-h', segs: spread([label('Jira', 10)], [T(fit(jira.why || 'not read', w - 12), { d: true })], w) }]
  const n = jira.new || 0
  const shut = open === undefined ? !n : !open
  const live = jira.tickets.filter((t) => t.rel !== 'story' && !t.closed)
  const blocked = live.filter((t) => statusTone(t) === 'red').length
  const right: Seg[] = n ? [T(`${n} new`, { c: 'amber' }), T('   '), { btn: { key: 'jira-seen', label: 'Mark read', press: 'jira-seen', plain: true } }]
    : [T('nothing new', { d: true }), ...(shut && live.length ? [T(` · ${live.length} open`, { d: true }), ...(blocked ? [T(' · ', { d: true }), T(`${blocked} blocked`, { c: 'red' })] : [])] : [])]
  const rows: Row[] = [{ key: 'jira-h', segs: spread(heading('Jira' + (storyKey ? ' · ' + storyKey : ''), !shut), right, w) }]
  if (shut) return rows
  const shown = (jira.events || []).slice(-NEWS_SHOWN)
  if (n) {
    const sub = (key: string, text: string): Row => ({ key, segs: [T('  '), T(text, { d: true })] })
    const keyW = Math.max(9, ...shown.map((e) => e.key.length + 2))
    rows.push(sub('jira-new-h', 'New since you last looked'))
    if (n > shown.length) rows.push({ key: 'jira-earlier', segs: [T('  '), T(`+${n - shown.length} earlier`, { d: true })] })
    const whoW = Math.min(18, Math.max(...shown.map((e) => e.who.length)))
    const atW = Math.max(...shown.map((e) => e.at.length))
    const whatW = Math.max(8, w - 2 - keyW - 2 - whoW - 2 - atW)
    shown.forEach((e, i) => rows.push({
      key: 'jira-ev-' + i,
      segs: [T('  '), link('jira-ev-' + i, e.key, e.url), T(' '.repeat(Math.max(1, keyW - e.key.length))), T(pad(e.what, whatW)), T('  '),
        T(pad(e.who, whoW), { d: true }), T('  '), T(e.at.padStart(atW), { d: true })],
    }))
    rows.push(blank('jira-g'))
    rows.push(sub('jira-t-h', 'Tickets'))
  }
  rows.push(...ticketTree(jira.tickets, w))
  return rows
}

// The tickets as a tree (the maintainer, 2026-10-07: "would like to see tickets and subtasks displayed in a tree"): the
// story; its subtasks in order, closed ones too (the maintainer, 2026-11-05: "I thought they would be displayed just the
// same but the status different"), each with the open tickets it links; then the open tickets the story links, grouped
// under Jira's own word for the link, blockers first ("blocked by ABC-3326"), each over its PRs in any repo; the closed
// links folded into the last line. Each line: the key (a link to Jira), its title, then status and assignee, each in one column for
// the whole tree; a PR's line: its number (a link), repo and title, and one word for where it stands.
type Branch = { lead: string; how: string; t?: JiraTicket; closed?: JiraTicket[]; pr?: LinkedPr }
const PR_TONE: Record<string, Tone> = { open: 'blue', deploying: 'blue', merged: 'amber', deployed: 'green', 'deploy failed': 'red', closed: 'dim' }
const prLines = (t: JiraTicket, lead: string): Branch[] =>
  (t.prs || []).map((pr, j, all) => ({ lead: lead + (j === all.length - 1 ? '╰─ ' : '├─ '), how: '', pr }))
const LINK_ORDER = ['blocked by', 'is blocked by', 'implements', 'relates to']
const howOf = (t: JiraTicket) => (t.how || 'linked').toLowerCase()
const rank = (t: JiraTicket) => (LINK_ORDER.includes(howOf(t)) ? LINK_ORDER.indexOf(howOf(t)) : LINK_ORDER.length)
const byHow = (a: JiraTicket, b: JiraTicket) => rank(a) - rank(b) || howOf(a).localeCompare(howOf(b))
const prKey = (pr: LinkedPr) => 'jira-pr-' + pr.repo + '-' + pr.number
function ticketTree(tickets: JiraTicket[], w: number): Row[] {
  const story = tickets.find((t) => t.rel === 'story')
  const subtasks = tickets.filter((t) => t.rel === 'subtask')
  const links = tickets.filter((t) => t.rel === 'linked' && !t.closed)
  const closed = tickets.filter((t) => t.rel === 'linked' && t.closed)
  const parent = (t: JiraTicket) => (subtasks.some((s) => s.key === t.via) ? t.via : '')    // under a subtask, else the story
  const kids = [...subtasks.map((t) => ({ t, closed: undefined, how: '', under: links.filter((l) => parent(l) === t.key).sort(byHow) })),
    ...links.filter((l) => !parent(l)).sort(byHow).map((t) => ({ t, closed: undefined, how: howOf(t), under: [] as JiraTicket[] })),
    ...(closed.length ? [{ t: undefined, closed, how: '', under: [] as JiraTicket[] }] : [])]
  const lines: Branch[] = story ? [{ lead: '', how: '', t: story }] : []
  kids.forEach((k, i) => {
    const last = i === kids.length - 1
    const down = last ? '   ' : '│  '
    const again = i > 0 && k.how !== '' && kids[i - 1]!.how === k.how                 // the word once per group
    lines.push({ lead: story ? (last ? '╰─ ' : '├─ ') : '', how: again ? ' ' : k.how, t: k.t, closed: k.closed })
    if (k.t && k.t.rel === 'linked') lines.push(...prLines(k.t, story ? down : ''))
    k.under.forEach((t, j) => {
      const end = j === k.under.length - 1
      lines.push({ lead: down + (end ? '╰─ ' : '├─ '), how: j > 0 && howOf(k.under[j - 1]!) === howOf(t) ? ' ' : howOf(t), t })
      lines.push(...prLines(t, down + (end ? '   ' : '│  ')))
    })
  })
  const howW = Math.min(16, Math.max(0, ...lines.map((b) => b.how.length))) + 2
  const head = (b: Branch): Seg[] => [T('  ' + b.lead, { d: true }), ...(b.how ? [T(pad(b.how, howW), { d: true })] : []),
    b.t ? link('jira-' + b.t.key, b.t.key, b.t.url) : b.pr ? link(prKey(b.pr), '#' + b.pr.number, b.pr.url)
      : T(b.closed!.length + ' closed', { d: true })]
  const live = tickets.filter((t) => !t.closed || t.rel !== 'linked')       // the rows with a status: all but the folded
  const statusW = Math.min(14, Math.max(0, ...live.map((t) => t.status.length), ...lines.map((b) => b.pr?.state.length || 0))) + 2
  const whoW = Math.min(16, Math.max(6, ...live.map((t) => (t.assignee || 'nobody').length)))
  const col = Math.min(Math.floor(w / 2), Math.max(...lines.map((b) => widthOf(head(b)))) + 2)   // where the titles start
  const titleW = w - col - statusW - whoW
  return lines.map((b): Row => {
    const left = head(b)
    const segs: Seg[] = [...left, T(' '.repeat(Math.max(1, col - widthOf(left))))]
    if (b.pr) {
      if (titleW >= 8) segs.push(T(pad(b.pr.repo + ' · ' + b.pr.title, titleW - 2) + '  ', { d: true }))
      const c = PR_TONE[b.pr.state]
      segs.push(T(fit(b.pr.state, w - widthOf(segs)), c ? tone(c) : {}))
      return { key: 'jira-t-' + prKey(b.pr), segs }
    }
    if (b.t) {
      const title = b.t.rel === 'story' ? 'story' : b.t.summary || ''
      if (titleW >= 8) segs.push(T(pad(title, titleW - 2) + '  ', { d: true }))
      const room = w - widthOf(segs)
      const status = pad(b.t.status, Math.min(statusW, room))
      const c = statusTone(b.t)
      segs.push(T(status, c ? tone(c) : {}),
        T(fit(b.t.assignee || 'nobody', room - status.length), b.t.assignee === 'you' ? {} : { d: true }))
      return { key: 'jira-t-' + b.t.key, segs }
    }
    // the closed tickets' keys as links, as many as fit
    const keys = b.closed || []
    const room = w - widthOf(segs)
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
export function slackRows(links: SlackLink[], w: number, open = true): Row[] {
  if (!links.length) return []
  const about = open ? 'Links from the story\'s notes. The board does not read replies.' : plural(links.length, 'thread link')
  const rows: Row[] = [{ key: 'slack-h', segs: spread(heading('Slack', open, 10), [T(fit(about, w - 13), { d: true })], w) }]
  if (!open) return rows
  links.forEach((l, i) => {
    const file = '  ' + l.file
    rows.push({ key: 'slack-' + i, segs: spread([link('slack-' + i, 'Open thread', l.url), T('  '), T(fit(l.what || 'No words beside the link', w - 15 - file.length), {})], [T(file, { d: true })], w) })
  })
  return rows
}
