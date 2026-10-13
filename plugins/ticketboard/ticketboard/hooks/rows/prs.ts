// A subtask's PRs as segments: the numbers as buttons after a dot in their colour, and an open PR's line end. Pure.
import type { Pr, Subtask } from '../model.ts'
import { pad, plural, T, tone, type BtnSeg, type Seg, type TextSeg } from './text.ts'

// A row's id: its key, or key@repo for a key whose Where names several repos
export const rowId = (s: { id?: string; key: string }) => s.id || s.key

// "waits merge · PR #353" → ["waits merge", "#353"]; "drafted · waits #353" → ["drafted", "waits #353"]
export function stateParts(state: string): [string, string] {
  const [word = '', ...rest] = String(state || '').split(' · ')
  return [word, rest.join(' · ').replace(/^PR /, '')]
}

type PrLike = { number: number; url: string; state?: string }
export const prBtn = (p: PrLike, scope = ''): BtnSeg => ({
  btn: { key: 'pr-' + scope + p.number, label: '#' + p.number, press: 'url:' + p.url, plain: true, dim: p.state === 'MERGED' },
})

// A PR's colour: its state's tone while open (red needs you, blue CI running, green approved, amber waits), dim merged
const prTone = (p: Pr) => (p.state === 'MERGED' ? { d: true } : tone(p.tone))

// The PR numbers of a row, each after a dot in its colour, as many as fit in `width`, then "+n"
export function chips(prs: Pr[], width: number, scope: string): { segs: Seg[]; width: number } {
  const out: Seg[] = []
  let used = 0
  for (let i = 0; i < prs.length; i++) {
    const p = prs[i]!
    const w = String(p.number).length + 2 + (out.length ? 1 : 0)
    const more = prs.length - i - 1
    if (used + w + (more ? 3 : 0) > width && out.length) {
      out.push(T(' +' + (prs.length - i), { d: true }))
      used += String(prs.length - i).length + 2
      break
    }
    if (out.length) out.push(T(' '))
    out.push(T('•', prTone(p)), prBtn(p, scope))
    used += w
  }
  return { segs: out, width: used }
}

export const chipsWidth = (prs: Pr[]) => prs.reduce((w, p, i) => w + String(p.number).length + 2 + (i ? 1 : 0), 0)

// The row's last column: its PRs as buttons, or the words of what it waits on
export function detailSegs(s: Subtask, detail: string, width: number): Seg[] {
  if (!(s.prs || []).length) return [T(pad(detail, width), { d: true })]
  const c = chips(s.prs, width, rowId(s) === s.key ? '' : 'row-' + rowId(s) + '-')   // the opened lines use rowId + '-'
  return [...c.segs, T(' '.repeat(Math.max(0, width - c.width)))]
}

// An open PR's line end: its state word, then CI, approvals, comments and change requests not already in the word
export function prDetails(p: Pr): TextSeg[] {
  if (p.state === 'MERGED') return [T('merged', { c: 'green' })]
  const out = [T(p.status, tone(p.tone))]
  const more: TextSeg[] = []
  if (p.ci_state === 'failed' && p.status !== 'CI failed') more.push(T('CI failed' + (p.ci_failed.length ? ' (' + p.ci_failed.join(', ') + ')' : ''), { c: 'red' }))
  if (p.ci_state === 'running' && p.status !== 'CI running') more.push(T('CI running', { c: 'blue' }))
  if (p.ci_state === 'passed') more.push(T('CI passed', { d: true }))
  if (p.ci_optional) more.push(T(plural(p.ci_optional, 'optional check') + ' failed', { d: true }))
  if (p.approvals) more.push(T(plural(p.approvals, 'approval'), { c: 'green' }))
  if (p.comments && !/comment/.test(p.status)) more.push(T(plural(p.comments, 'comment'), { c: 'red' }))
  if (p.changes && p.status !== 'changes asked') more.push(T('changes asked', { c: 'red' }))
  for (const m of more) out.push(T(' · ', { d: true }), m)
  return out
}
