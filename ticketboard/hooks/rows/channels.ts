// The channels card: one row per channel (name, which opens the file; the sides, this session's own in full colour;
// the last message; what is new for it), the joined ones first, then the story folder's not joined. Pure.
import type { BoardData, Channel, Joined } from '../model.ts'
import { fit, label, spin, spread, T, widthOf, type Row, type Seg } from './text.ts'

export function channelRows(data: BoardData, w: number, rejoining: string[] = [], auto = false): Row[] {
  const joined = data.joined || []
  const files = new Set(joined.map((c) => c.file))
  const story = (data.channels || []).filter((c) => !files.has(c.file))
  if (!joined.length && !story.length) return []
  const ended = data.joined_ended ? ` · ${data.joined_ended} closed or left` : ''
  const toggle: Seg[] = joined.length ? [T('   '), { btn: { key: 'auto-rejoin', label: 'auto-rejoin ' + (auto ? 'on' : 'off'), press: 'toggle-auto', plain: true, hotkey: 'a', ...(auto ? {} : { dim: true }) } }] : []
  const rows: Row[] = [{ key: 'chan-h', segs: spread([label('CHANNELS', 10)], [T((joined.length ? 'joined in this session' : 'in the story folder') + ended, { d: true }), ...toggle], w) }]
  const nameW = Math.min(22, Math.max(...[...joined, ...story].map((c) => c.name.length)) + 2)
  // The sides with this session's own in full colour, the others dim; then when the last message came
  const facts = (c: Channel | Joined, room: number): Seg[] => {
    const sides = (c.sides || '').split(' ⇄ ').filter(Boolean)
    const me = 'me' in c ? c.me : ''
    const segs: Seg[] = []
    sides.forEach((x, i) => segs.push(...(i ? [T(' ⇄ ', { d: true })] : []), T(x, x === me ? {} : { d: true })))
    if (c.last) segs.push(T(' · last ' + c.last, { d: true }))
    return widthOf(segs) <= room ? segs : [T(fit(segs.map((x) => ('t' in x ? x.t : '')).join(''), room), { d: true })]
  }
  const line = (c: Channel | Joined, key: string, status: Seg[]): Row => ({
    key,
    segs: spread([{ btn: { key: key + '-open', label: fit(c.name, nameW - 2), press: 'url:' + c.file, plain: true } },
      T(' '.repeat(Math.max(2, nameW - Math.min(c.name.length, nameW - 2)))), ...facts(c, w - nameW - widthOf(status) - 1)], status, w),
  })
  for (const c of joined) {
    // Watching (this session's watch runs) or not, what waits for it, and a button to join again when it does not
    const n = c.new.length
    const status: Seg[] = []
    if (n) status.push(T(`${n} new`, { c: 'amber' }), T('  '))
    if (c.watching) status.push(T('● ', { c: 'green' }), T('watching', { d: true }))
    else if (rejoining.includes(c.file)) status.push(spin('spin-rejoin-' + c.name), T(' rejoining', { c: 'blue' }))
    else {
      status.push(T('○ ', { c: 'amber' }), T('not watching', { c: 'amber' }), T('  '),
        { btn: { key: 'rejoin-' + c.name, label: 'rejoin', press: 'rejoin:' + c.file } })
    }
    rows.push(line(c, 'chan-' + c.name, status))
  }
  for (const c of story) {
    const status = c.unanswered.length ? [T(`${c.unanswered.length} unanswered`, { c: 'amber' })] : [T('not joined', { d: true })]
    rows.push(line(c, 'chan-' + c.name, status))
  }
  return rows
}
