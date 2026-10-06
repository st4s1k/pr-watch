// The acceptance card (the ACs grouped by state, never one mark per AC) and the next card (what needs you, what is
// next, what is approved, what waits, branches no Where names). Pure.
import type { Acceptance, BoardData, PrRef, Tone } from '../model.ts'
import { prBtn } from './prs.ts'
import { card, fit, label, pad, spread, T, tone, type CardNode, type Row, type Seg } from './text.ts'

// The acceptance header: "6 of 6 met" when all are, else how many are in each state ("1 met · 5 in review")
const AC_WORDS: Record<string, string> = { met: 'met', tested: 'tested', running: 'CI running', failing: 'failing', missing: 'test not found',
  review: 'in review', drafted: 'drafted', open: 'open', waits: 'waiting', untested: 'untested', loose: 'untracked',
  ignored: 'ignored' }
export function accSummary(acc: Acceptance): string {
  const nfr = acc.groups.filter((g) => g.acs.startsWith('NFR'))
  const nfrText = nfr.length ? ' · NFR ' + nfr.filter((g) => g.state === 'met').length + ' of ' + nfr.length + ' met' : ''
  if (acc.total && acc.met === acc.total) return `${acc.met} of ${acc.total} met` + nfrText
  const count: Record<string, number> = {}
  for (const g of acc.groups.filter((x) => !x.acs.startsWith('NFR'))) {
    const n = g.acs.replace(/^AC /, '').split(', ').reduce((sum, part) => {
      const r = part.split('–').map(Number)
      return sum + (r.length === 2 ? r[1]! - r[0]! + 1 : 1)
    }, 0)
    count[g.state] = (count[g.state] || 0) + n
  }
  return Object.keys(AC_WORDS).filter((k) => count[k]).map((k) => `${count[k]} ${AC_WORDS[k]}`).join(' · ') + nfrText
}

export function acceptanceCard(acc: Acceptance, w: number): CardNode {
  const rows: Row[] = [{ key: 'acc-h', segs: spread([label('ACCEPTANCE', 10)], [T(accSummary(acc), { d: true })], w) }]
  const acsW = Math.max(9, ...acc.groups.map((g) => g.acs.length + 2))
  const whatW = Math.max(...acc.groups.map((g) => g.what.length))
  for (const g of acc.groups) {
    const need = g.need ? [T('  ·  ', { d: true }), T(g.need, { c: 'amber' })] : []
    const needW = g.need ? 5 + g.need.length : 0
    const room = Math.min(whatW, w - 2 - acsW - needW)
    rows.push({
      key: 'acc-' + g.acs,
      segs: [T(g.mark + ' ', tone(g.tone)), T(pad(g.acs, acsW)), T(need.length ? pad(g.what, room) : fit(g.what, room), { d: true }), ...need],
    })
  }
  return card('acceptance', rows)
}

// Next, what needs you, what is approved, waits: a coloured word, then the line. Null when there is nothing to say.
const LW = 11
export function nextCard(data: BoardData, w: number): CardNode | null {
  const room = w - LW
  const next: Row[] = []
  const prLine = (key: string, word: string, c: Tone, prs: PrRef[], withStatus: boolean): Row => {
    const segs: Seg[] = [T(pad(word, LW), { b: true, c })]
    let used = 0
    prs.forEach((p, i) => {
      const text = withStatus ? ' ' + p.status : ''
      const width = (i ? 5 : 0) + String(p.number).length + 1 + text.length
      if (used + width > room) return
      if (i) segs.push(T('  ·  ', { d: true }))
      segs.push(prBtn(p, key + '-'), T(text, tone(withStatus ? 'red' : 'dim')))
      used += width
    })
    return { key, segs }
  }
  if ((data.attention || []).length) next.push(prLine('needs', 'Needs you', 'red', data.attention, true))
  if (data.next) next.push({ key: 'next', segs: [T(pad('Next', LW), { b: true, c: 'blue' }), T(fit(data.next, room))] })
  if ((data.approved || []).length) next.push(prLine('approved', 'Approved', 'green', data.approved, false))
  if (data.waits) next.push({ key: 'waits', segs: [T(pad('Waits', LW), { b: true, c: 'amber' }), T(fit(data.waits, room))] })
  // A branch of this story in a repo WORK.md's Where does not name: the board does not read it
  for (const u of data.unlisted || []) {
    next.push({ key: 'unlisted-' + u.repo, segs: [T(pad('Not listed', LW), { b: true, c: 'amber' }),
      T(fit(u.repo + ': ' + u.branches.join(', ') + ' · add the repo to Where in WORK.md', room))] })
  }
  return next.length ? card('next', next) : null
}
