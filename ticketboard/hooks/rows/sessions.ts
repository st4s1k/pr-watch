// The sessions card: one row per other Claude session on this Mac (name, repo and branch, busy or idle and since
// when, message, and close once talked to). Under one with a conversation: its last message (all of them when
// opened), a delivery notice, the box being typed. A session that ended keeps its conversation, dim. Pure.
import type { BoardData, Convos, Msg, Session } from '../model.ts'
import { ago, fit, label, pad, spread, T, widthOf, type Row, type Seg } from './text.ts'

// The conversations and what the person does with them: whose are opened, whose box is open, its lines so far
export type Talk = { convo: Convos; open: string[]; composing: string; draft: string[] }

export function sessionRows(data: BoardData, w: number, talk: Partial<Talk>): Row[] {
  const convo = talk.convo || {}
  const live = data.sessions || []
  const ended: Session[] = Object.keys(convo).filter((k) => !convo[k]!.closed && !live.some((x) => x.sessionId === k))
    .map((k) => ({ sessionId: k, name: convo[k]!.name || k, ended: true }))
  const list = [...live, ...ended]
  if (!list.length) return []
  const rows: Row[] = [{ key: 'sess-h', segs: spread([label('Sessions', 10)], [T('on this Mac', { d: true })], w) }]
  const nameW = Math.min(18, Math.max(...list.map((x) => x.name.length)) + 2)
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
