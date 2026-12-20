// The Stories view: the stories of this repo's local branches, one row each with its branches under it, then the
// repo's other stories in the tickets folder ("no branch yet"); a press shows that story's board, in this session
// only, until the next pick (a story with no branch asks first whether to start its ticket workflow: start.ts). The
// one shown has the blue edge; "this branch" marks the checked-out branch's story, which the board follows until a
// pick. Each row: key and title, the branch mark and the other sessions on it, the Jira status. Closed ones fold into
// one row; branches with no story folder, one line; last, a box for a ticket key to start. Pure.
import type { Data, StoryRow } from '../model.ts'
import { blank, buttonRow, card, fit, heading, pad, spin, spread, T, wrap, type BoardNode, type Row, type Seg } from './text.ts'

export const STORIES_BTN: Seg = { btn: { key: 'view-stories', label: 'Show stories', press: 'view:stories', plain: true, hotkey: 's' } }

// A story picked a moment ago, while it is read: its key and title at once, so the press is seen
export function openingNodes(o: { key: string; title: string }, w: number): BoardNode[] {
  return [card('opening', [
    { key: 'opening', segs: [spin('spin-opening'), T(' '), T('Opening ', { d: true }), T(o.key, { b: true, c: 'blue' }), T('  '),
      T(fit(o.title, Math.max(0, w - 12 - o.key.length)), { b: true })] },
    { key: 'opening-what', segs: [T('  '), T(fit('Reading WORK.md, git and GitHub…', w - 2), { d: true })] },
  ])]
}

// Whether to start a ticket's workflow (start.ts asks), in place of the board until a button answers: what starts, then
// the answers, Start last; no hotkey, so that no stray key starts one. A key with no story folder has no board to show.
export function offerNodes(key: string, stories: readonly StoryRow[], w: number): BoardNode[] {
  const s = stories.find((x) => x.key === key)
  const q = s ? `Start the ticket workflow for ${key} (${s.title})?` : `Start the ticket workflow for ${key}, which has no story folder yet?`
  const btn = (k: string, label: string): Seg => ({ btn: { key: 'offer-' + k, label, press: 'offer:' + k } })
  return [card('offer', [
    ...wrap(q, w).map((t, i) => ({ key: 'offer-q' + (i || ''), segs: [T(t, { b: true })] })),
    blank('offer-g'),
    ...wrap('Start renames this session, then runs /ticket-workflow start ' + key + '. The skill first checks what is already done.', w)
      .map((t, i) => ({ key: 'offer-what' + (i || ''), segs: [T(t, { d: true })] })),
  ]), buttonRow([btn('cancel', 'Cancel'), ...(s ? [btn('show', 'Show the board only')] : []), btn('start', 'Start the workflow')])]
}

// A ticket started from the board while its story folder is not there yet: the skill's step 1 saves the export
export function startingNodes(key: string, w: number): BoardNode[] {
  return [card('starting', [
    { key: 'starting', segs: [spin('spin-starting'), T(' '), T('Starting ', { d: true }), T(key, { b: true, c: 'blue' })] },
    ...wrap('The ticket-workflow skill reads the ticket first. The board shows the story once its export is in the tickets folder.', w - 2)
      .map((t, i) => ({ key: 'starting-what' + (i || ''), segs: [T('  '), T(t, { d: true })] })),
  ])]
}

export function storyNodes(data: Data & { stories: StoryRow[] }, w: number, showClosed: boolean, checking = false, unfolded = true): BoardNode[] {
  const all = data.stories
  const open = all.filter((s) => !s.closed)
  const closed = all.filter((s) => s.closed)
  // While Refresh reads, the corner says so, as the story card's does (requested on 2026-10-08 when Refresh gave no feedback)
  // Folded, it says how many: "4 stories · 1 closed"
  const count = `${open.length} ${open.length === 1 ? 'story' : 'stories'}` + (closed.length ? ` · ${closed.length} closed` : '')
  const corner = checking ? [spin('spin-refresh'), T(' refreshing', { d: true })] : [T(fit(unfolded ? `${data.service} · branches and story folders` : count, w - 12), { d: true })]
  const rows: Row[] = [{ key: 'st-h', segs: spread(heading('Stories', unfolded, 9), corner, w) }]
  const tags = (s: StoryRow) => [s.this ? 'this branch' : '', s.sessions.join(', ')].filter(Boolean).join(' · ')
  const keyW = Math.max(7, ...all.map((s) => s.key.length)) + 2
  const statusW = Math.min(14, Math.max(0, ...all.map((s) => s.status.length)))
  // The title keeps at least 20 columns: the tags give way first
  const tagW = Math.max(0, Math.min(28, Math.max(0, ...all.map((s) => tags(s).length)), w - 1 - keyW - 20 - 2 - statusW - 2))
  const titleW = w - 1 - keyW - 2 - statusW - (tagW ? tagW + 2 : 0)
  // The story's local branches under its title, dim, as many as fit
  const branchRow = (s: StoryRow): Row => ({ key: 'st-b-' + s.key, segs: [T(' '.repeat(1 + keyW)),
    T(fit(s.branches.length ? '⎇ ' + s.branches.map((b) => b.replace(/^feature\//, '')).join(', ') : 'no branch yet', w - 1 - keyW), { d: true })] })
  const line = (s: StoryRow): Row => ({
    key: 'st-' + s.key,
    hover: true,
    segs: [T(s.shown ? '▎' : ' ', s.shown ? { c: 'blue' } : {}),
      { btn: { key: 'pick-' + s.key, label: pad(s.key, keyW) + pad(s.title, titleW), press: 'pick:' + s.key, plain: true, ...(s.closed ? { dim: true } : {}) } },
      ...(tagW ? [T('  '), T(pad(tags(s), tagW), s.this ? { c: 'blue' } : { d: true })] : []),
      T('  '), T(pad(s.status, statusW), s.status.toLowerCase() === 'blocked' ? { c: 'amber' } : { d: true })],
  })
  const both = (s: StoryRow) => [line(s), ...(s.branches.length || !s.this ? [branchRow(s)] : [])]
  for (const s of open) rows.push(...both(s))
  if (closed.length) {
    rows.push({ key: 'st-closed', segs: [T(' '), { btn: { key: 'stories-closed', label: (showClosed ? '▾ ' : '▸ ') + closed.length + ' closed', press: 'stories-closed', plain: true, dim: true } }] })
    if (showClosed) for (const s of closed) rows.push(...both(s))
  }
  if ((data.no_story || []).length) {
    rows.push({ key: 'st-loose', segs: [T(' '), T(fit('No story folder for ' + (data.no_story || []).map((b) => b.replace(/^feature\//, '')).join(', '), w - 1), { d: true })] })
  }
  rows.push({ key: 'st-start', segs: [T(' '), T('Another ticket  ', { d: true }),
    { input: { key: 'start-key', sessionId: '', placeholder: 'Ticket key, such as ABC-123', columns: Math.max(10, w - 17 - 12), submit: 'Start', focus: false } }] })
  rows.push(blank('st-g'))
  wrap('Pick a story to see its board in this session. It stays until you pick again, whoever switches the branch. ' +
    'Until you pick one, the board shows the story of the checked-out branch. A story with no branch yet, or a key ' +
    'typed above, asks before it starts the ticket workflow.', w)
    .forEach((text, i) => rows.push({ key: 'st-hint-' + i, segs: [T(text, { d: true })] }))
  const btns: Seg[] = data.ok ? [{ btn: { key: 'view-board', label: 'Show board', press: 'view:board', plain: true, hotkey: 'b' } }] : []
  if (data.ok && data.pinned) btns.push({ btn: { key: 'follow-branch', label: 'Follow branch', press: 'follow-branch', plain: true, hotkey: 'c' } })
  btns.push({ btn: { key: 'refresh', label: 'Refresh', press: 'refresh', plain: true, hotkey: 'r' } })
  return [card('stories', unfolded ? rows : rows.slice(0, 1)), buttonRow(btns, checking)]
}
