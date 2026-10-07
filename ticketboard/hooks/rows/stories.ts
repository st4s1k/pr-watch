// The Stories view: the stories of this repo's local branches, one row each with its branches under it; a press shows
// that story's board, in this session only, until the next pick. The one shown has the blue edge; "this branch" marks
// the checked-out branch's story, which the board follows until a pick. Each row: key and title, the branch mark and
// the other sessions on it, the Jira status. Closed ones fold into one row; branches with no story folder, one line.
// Pure.
import type { Data, StoryRow } from '../model.ts'
import { blank, card, CARD_PAD, fit, label, pad, spin, spread, T, wrap, type BoardNode, type Row, type Seg } from './text.ts'

export const STORIES_BTN: Seg = { btn: { key: 'view-stories', label: 'stories', press: 'view:stories', plain: true, hotkey: 's' } }

// A story picked a moment ago, while it is read: its key and title at once, so the press is seen
export function openingNodes(o: { key: string; title: string }, w: number): BoardNode[] {
  return [card('opening', [
    { key: 'opening', segs: [spin('spin-opening'), T(' '), T('Opening ', { d: true }), T(o.key, { b: true, c: 'blue' }), T('  '),
      T(fit(o.title, Math.max(0, w - 12 - o.key.length)), { b: true })] },
    { key: 'opening-what', segs: [T('  '), T(fit('reading WORK.md, git and GitHub…', w - 2), { d: true })] },
  ])]
}

export function storyNodes(data: Data & { stories: StoryRow[] }, w: number, showClosed: boolean): BoardNode[] {
  const all = data.stories
  const open = all.filter((s) => !s.closed)
  const closed = all.filter((s) => s.closed)
  const rows: Row[] = [{ key: 'st-h', segs: spread([label('STORIES', 11)], [T(`${data.service} · local branches`, { d: true })], w) }]
  const tags = (s: StoryRow) => [s.this ? 'this branch' : '', s.sessions.join(', ')].filter(Boolean).join(' · ')
  const keyW = Math.max(...all.map((s) => s.key.length)) + 2
  const statusW = Math.min(14, Math.max(0, ...all.map((s) => s.status.length)))
  // The title keeps at least 20 columns: the tags give way first
  const tagW = Math.max(0, Math.min(28, Math.max(0, ...all.map((s) => tags(s).length)), w - 1 - keyW - 20 - 2 - statusW - 2))
  const titleW = w - 1 - keyW - 2 - statusW - (tagW ? tagW + 2 : 0)
  // The story's local branches under its title, dim, as many as fit
  const branchRow = (s: StoryRow): Row => ({ key: 'st-b-' + s.key, segs: [T(' '.repeat(1 + keyW)),
    T(fit('⎇ ' + s.branches.map((b) => b.replace(/^feature\//, '')).join(', '), w - 1 - keyW), { d: true })] })
  const line = (s: StoryRow): Row => ({
    key: 'st-' + s.key,
    hover: true,
    segs: [T(s.shown ? '▎' : ' ', s.shown ? { c: 'blue' } : {}),
      { btn: { key: 'pick-' + s.key, label: pad(s.key, keyW) + pad(s.title, titleW), press: 'pick:' + s.key, plain: true, ...(s.closed ? { dim: true } : {}) } },
      ...(tagW ? [T('  '), T(pad(tags(s), tagW), s.this ? { c: 'blue' } : { d: true })] : []),
      T('  '), T(pad(s.status, statusW), s.status.toLowerCase() === 'blocked' ? { c: 'amber' } : { d: true })],
  })
  const both = (s: StoryRow) => [line(s), ...(s.branches.length ? [branchRow(s)] : [])]
  for (const s of open) rows.push(...both(s))
  if (closed.length) {
    rows.push({ key: 'st-closed', segs: [T(' '), { btn: { key: 'stories-closed', label: (showClosed ? '▾ ' : '▸ ') + closed.length + ' closed', press: 'stories-closed', plain: true, dim: true } }] })
    if (showClosed) for (const s of closed) rows.push(...both(s))
  }
  if ((data.no_story || []).length) {
    rows.push({ key: 'st-loose', segs: [T(' '), T(fit('No story folder: ' + (data.no_story || []).map((b) => b.replace(/^feature\//, '')).join(', '), w - 1), { d: true })] })
  }
  rows.push(blank('st-g'))
  wrap('Pick a story to see its board in this session. It stays until you pick again, whoever switches the branch. ' +
    'Until you pick one, the board shows the story of the checked-out branch.', w)
    .forEach((text, i) => rows.push({ key: 'st-hint-' + i, segs: [T(text, { d: true })] }))
  const btns: Seg[] = [{ btn: { key: 'view-board', label: 'board', press: 'view:board', plain: true, hotkey: 'b' } }]
  if (data.ok && data.pinned) btns.push({ btn: { key: 'follow-branch', label: 'back to branch', press: 'follow-branch', plain: true, hotkey: 'c' } })
  btns.push({ btn: { key: 'refresh', label: 'Refresh', press: 'refresh', plain: true, hotkey: 'r' } })
  const segs: Seg[] = [T(' '.repeat(1 + CARD_PAD))]
  btns.forEach((x, i) => segs.push(...(i ? [T('     ')] : []), x))
  return [card('stories', rows), { k: 'row', key: 'buttons', segs }]
}
