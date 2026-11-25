// The story card (key and title with the countdown, its facts, the bar with its share, the legend) and the planning
// card (steps 1–6, while they are not all done). Folded, each is its heading with its share. Pure.
import { pausedLine } from '../text.ts'
import type { BarPart, BoardData, StepState, Tone } from '../model.ts'
import { blank, card, fit, heading, mark, pad, spin, spread, T, tone, widthOf, wrap, type CardNode, type Row, type Seg, type TextSeg } from './text.ts'

export const STEP_MARK: Record<StepState, [string, Tone | null]> = { done: ['✓', 'green'], now: ['◐', 'blue'], failed: ['✗', 'red'], todo: ['○', null] }

// What the story card's corner says: a refresh running, the countdown to the next GitHub check, or the read's time, and
// the Pause / Resume button; paused, the time of the last change (pause.ts) instead
export type Corner = { checking?: boolean; left?: number | null; paused?: number | null }

export const pauseButton = (paused: boolean): Seg => ({ btn: { key: 'pause', label: paused ? 'Resume' : 'Pause', press: 'pause', plain: true, hotkey: 'p' } })

export function storyCard(data: BoardData, w: number, problem: string, corner: Corner, open = true): CardNode {
  const st = data.story
  const story: Row[] = []
  const b = data.bar
  const counts = data.counts                                   // the program's numbers; none from an older program, then none is said
  const pct = counts ? `${counts.percent}%` : ''
  const paused = corner.paused != null
  const time: Seg[] = paused ? (open ? [] : [T('paused', { c: 'amber' })])
    : corner.checking ? [spin('spin-refresh'), T(' refreshing', { d: true })] : corner.left != null ? [T(`↻ ${corner.left}s`, { d: true })] : [T(data.now || '', { d: true })]
  const share = [pct, `${b.done} of ${b.total} steps`].filter(Boolean).join(' · ')
  const when: Seg[] = [...(open ? [] : [T(share + '   ', { d: true })]), ...time, ...(time.length ? [T('   ')] : []), pauseButton(paused)]
  const titleW = w - 2 - st.key.length - 2 - widthOf(when) - 2
  story.push({ key: 'title', segs: spread([mark(open), T(st.key, { b: true, c: 'blue' }), T('  '), T(fit(st.title, titleW), { b: true })], when, w) })
  if (!open) return card('story', story)
  if (paused) story.push({ key: 'paused', segs: [T(fit(pausedLine(corner.paused!), w), { c: 'amber' })] })
  const n = counts?.subtasks                                   // 0: its own one
  const subtasks = n === undefined ? '' : n ? n + (n === 1 ? ' subtask' : ' subtasks') : 'no subtasks'
  const meta = [st.code, st.kind, subtasks, data.branch ? (data.away ? data.service + ' on ' : 'on ') + data.branch : '',
    data.pinned ? 'picked' : ''].filter(Boolean).join('  ·  ')
  story.push({ key: 'meta', segs: [T(fit(meta, w), { d: true })] })
  wrap(problem, w).forEach((t, i) => story.push({ key: 'problem' + (i || ''), segs: [T(t, { c: 'red' })] }))
  story.push(blank('s1'))
  const barW = Math.max(10, w - 2 - 4)
  story.push({
    key: 'bar',
    segs: [{ paint: { key: 'bar', kind: 'bar', columns: barW, parts: b.segments || [], total: b.total }, alt: barAlt(b.segments || [], b.total, barW) },
      T('  '), T(pct.padStart(4), { b: true })],
  })
  story.push({ key: 'legend', segs: legendRow(data, w) })
  return card('story', story)
}

// The legend; with no room left, the step count goes first (the percentage says it), then planning
function legendRow(data: BoardData, w: number): Seg[] {
  const legend: Seg[] = []
  const items = data.legend.map((l) => [T('● ', tone(l.tone)), T(`${l.count} ${l.label}`), T('   ')])
  let used = 0
  items.forEach((it, i) => {
    const iw = widthOf(it)
    const more = items.length - i
    if (legend.length === i * 3 && used + iw <= w - (more > 1 ? 9 : 0)) {
      legend.push(...it)
      used += iw
    } else if (legend.length === i * 3) legend.push(T(`+${more} more`, { d: true }), T('   '))
  })
  const plan = [T(data.planning.done ? '✓ ' : '○ ', data.planning.done ? { c: 'green' } : { d: true }), T('planning', { d: true })]
  const steps = data.bar.total ? [T(`${data.bar.done} of ${data.bar.total} steps`, { d: true })] : []
  return widthOf(legend) + widthOf(plan) + 1 + widthOf(steps) <= w ? spread([...legend, ...plan], steps, w)
    : widthOf(legend) + widthOf(plan) <= w ? [...legend, ...plan] : legend
}

// Planning, while steps 1–6 are not all done
export function planningCard(data: BoardData, w: number, open = true): CardNode {
  const done = data.counts ? [T(`${data.counts.planned} of ${data.planning.steps.length} done`, { d: true })] : []
  const plan: Row[] = [{ key: 'plan-h', segs: spread(heading('Planning', open, 10), done, w) }]
  if (!open) return card('planning', plan)
  data.planning.steps.forEach((p, i) => {
    const [m, c] = STEP_MARK[p.state] || STEP_MARK.todo
    const last = i === data.planning.steps.length - 1
    plan.push({
      key: 'plan-' + p.name,
      segs: [T(last ? '╰─ ' : '├─ ', { d: true }), T(m, tone(c)), T(' '),
        T(pad(p.name, 14), p.state === 'todo' ? { d: true } : {}), T(fit(p.fact, w - 20), { d: true })],
    })
  })
  return card('planning', plan)
}

// The story bar as text, for a surface with no Raster: each part in its colour, then the track
export function barAlt(parts: BarPart[], total: number, width: number): TextSeg[] {
  const segs: TextSeg[] = []
  let used = 0
  for (const s of parts) {
    const n = Math.min(width - used, Math.round((s.steps / Math.max(1, total)) * width))
    if (n > 0) segs.push(T('━'.repeat(n), { c: s.tone }))
    used += Math.max(0, n)
  }
  if (width - used > 0) segs.push(T('━'.repeat(width - used), { d: true }))
  return segs
}
