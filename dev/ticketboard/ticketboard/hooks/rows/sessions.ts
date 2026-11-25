// The sessions card: one row per other Claude session on this Mac (name, repo and branch, busy or idle and since
// when, message, and close once talked to). Under one with a conversation: its last message (all of them when
// opened), a delivery notice, the box being typed. The sessions that ended keep their conversations, folded into one
// row until it is pressed. SHOWN of them at a time, from `top`; ▲ ▼ in the title move them a page, and once the card
// is selected (a click in it) the wheel and the arrow keys a row (scroll.ts), as devboard's lists. With no conversation
// going it is one line, until opened. Pure.
import type { BoardData, Convos, Data, Msg, Session } from '../model.ts'
import { ago, fit, heading, pad, plural, spread, T, widthOf, type Row, type Seg } from './text.ts'

// The conversations and what the person does with them: whose are opened, whose box is open, its lines so far; the
// first session shown, the ended ones unfolded, the card selected
export type Talk = { convo: Convos; open: string[]; composing: string; draft: string[]; top: number; showEnded: boolean; selected: boolean }

export const SHOWN = 6
export const clampTop = (top: number, n: number) => Math.max(0, Math.min(top, n - SHOWN))

// The live sessions, and the ended ones that still hold a conversation
export function sessionLists(data: Data | null, convo: Convos) {
  const live = (data && data.ok && data.sessions) || []
  const ended: Session[] = Object.keys(convo).filter((k) => !convo[k]!.closed && !live.some((x) => x.sessionId === k))
    .map((k) => ({ sessionId: k, name: convo[k]!.name || k, ended: true }))
  return { live, ended }
}

// How many sessions the card scrolls through
export const scrolled = (data: Data | null, talk: Partial<Talk>) => {
  const { live, ended } = sessionLists(data, talk.convo || {})
  return live.length + (talk.showEnded ? ended.length : 0)
}

export function sessionRows(data: BoardData, w: number, talk: Partial<Talk>, open?: boolean): Row[] {
  const convo = talk.convo || {}
  const { live, ended } = sessionLists(data, convo)
  const all = [...live, ...(talk.showEnded ? ended : [])]
  if (!live.length && !ended.length) return []
  const talking = Boolean(talk.composing || talk.selected) || [...live, ...ended].some((x) => !convo[x.sessionId]?.closed && (convo[x.sessionId]?.msgs || []).length)
  if (open === false || (open === undefined && !talking)) {
    const busy = data.counts?.busy                       // the program counts them
    return [{ key: 'sess-h', segs: spread(heading('Sessions', false), [T(`${live.length} on this Mac` + (busy ? ` · ${busy} busy` : ''), { d: true })], w) }]
  }
  const top = clampTop(talk.top || 0, all.length)
  const list = all.slice(top, top + SHOWN)
  const scrolls = all.length > SHOWN
  const arrows: Seg[] = scrolls ? [T('  '), { btn: { key: 'sess-up', label: '▲', press: 'sess-up', plain: true, ...(top ? {} : { dim: true }) } },
    T(' '), { btn: { key: 'sess-down', label: '▼', press: 'sess-down', plain: true, ...(top + SHOWN < all.length ? {} : { dim: true }) } }] : []
  const rows: Row[] = [{ key: 'sess-h', segs: spread([...heading('Sessions', true), ...(scrolls ? [T('  '), T(`${top + 1}–${top + list.length} of ${all.length}`, { d: true })] : [])],
    [T('on this Mac', { d: true }), ...arrows], w) }]
  const nameW = Math.min(18, Math.max(4, ...all.map((x) => x.name.length)) + 2)                   // all: no jump as it scrolls
  const room = w - 3 - 2 - 6
  const msgRow = (key: string, m: Msg): Row => ({
    key,
    segs: [T(m.dir === 'out' ? '   ↗ ' : '   ↙ ', m.dir === 'out' ? { d: true } : { c: 'blue' }), T(pad(m.at || '', 6), { d: true }),
      T(fit(m.text.replace(/\s*\n\s*/g, ' ⏎ '), room), m.dir === 'out' ? { d: true } : {})],
  })
  for (const x of list) {
    const c = convo[x.sessionId]
    const msgs = (c && !c.closed && c.msgs) || []
    const busy = x.status === 'busy'
    const right: Seg[] = x.ended ? [T('ended', { d: true })]
      : [T(busy ? '● ' : '○ ', busy ? { c: 'blue' } : { d: true }), T(`${x.status || '?'} ${ago(x.for_s)}`.padEnd(10), { d: true }), T('  '),
        { btn: { key: 'message-' + x.sessionId, label: 'Message', press: 'message:' + x.sessionId, plain: true, ...(msgs.length ? {} : { dim: true }) } },
        ...(msgs.length ? [T('  '), { btn: { key: 'close-' + x.sessionId, label: 'Close', press: 'close:' + x.sessionId, plain: true, dim: true } }] : [])]
    const name: Seg = msgs.length
      ? { btn: { key: 'peer-' + x.sessionId, label: fit(x.name, nameW - 2), press: 'peer:' + x.sessionId, plain: true } }
      : T(fit(x.name, nameW - 2), x.ended ? { d: true } : {})
    const nameUsed = Math.min(x.name.length, nameW - 2)
    const where = [x.repo, x.branch].filter(Boolean).join(' ')
    rows.push({
      key: 'sess-' + x.sessionId,
      hover: true,
      segs: spread([name, T(' '.repeat(nameW - nameUsed)), T(fit(where, w - nameW - widthOf(right) - 1), { d: true })], right, w),
    })
    const shown = (talk.open || []).includes(x.sessionId) ? msgs.slice(-12) : msgs.slice(-1)
    shown.forEach((m, i) => rows.push(msgRow('sess-msg-' + x.sessionId + '-' + i, m)))
    if (c && c.notice) rows.push({ key: 'sess-note-' + x.sessionId, segs: [T('   ◷ ', { c: 'amber' }), T(fit(c.notice, w - 5), { c: 'amber' })] })
    if (talk.composing === x.sessionId) rows.push(...composeRows(x, talk.draft || [], w))
  }
  if (ended.length) {
    rows.push({ key: 'sess-ended', segs: [T(' '), { btn: { key: 'sess-ended', label: (talk.showEnded ? '▾ ' : '▸ ') + ended.length + ' ended',
      press: 'sess-ended', plain: true, dim: true } }] })
  }
  // Closed terminals' sessions, stuck exiting until their terminal app quits, are left off; one dim line says so (the
  // maintainer, 2026-10-10: "need a button in ticketboard to clear sessions for terminals that were closed, or do it
  // automatically"; pr-watch-dev: no button, the rule does it, one line says it)
  const n = data.closed_terminals || 0
  if (n) rows.push({ key: 'sess-closed', segs: [T(' '), T(fit(`${plural(n, 'closed terminal')} hidden: the terminal app keeps ${n === 1 ? 'it' : 'them'} until it quits`, w - 1), { d: true })] })
  return rows
}

// The message box under a session: the lines so far, the field, send and cancel, how it works
function composeRows(x: Session, draft: string[], w: number): Row[] {
  const rows: Row[] = draft.map((line, i) => ({ key: 'sess-draft-' + i, segs: [T('   │ ', { d: true }), T(fit(line, w - 5))] }))
  rows.push({
    key: 'sess-compose-' + x.sessionId,
    segs: [T('   │ ', { d: true }),
      { input: { key: 'msg-' + x.sessionId, sessionId: x.sessionId, placeholder: draft.length ? 'Next line, or Enter to send' : 'What you need from ' + x.name, columns: Math.max(10, w - 5 - 20) } },
      T('  '), { btn: { key: 'send-' + x.sessionId, label: 'Send', press: 'send-compose', plain: true } },
      T('  '), { btn: { key: 'cancel-' + x.sessionId, label: 'Cancel', press: 'cancel-compose', plain: true, dim: true } }],
  })
  rows.push({ key: 'sess-hint', segs: [T('   ', {}), T(fit('Press Enter to add a line, and Enter on an empty line to send. The board sends it as you typed it.', w - 3), { d: true })] })
  return rows
}
