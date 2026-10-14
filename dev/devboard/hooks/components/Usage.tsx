// Usage: two lines of one shape, the 5-hour window and then the week, each its % in one column over a thin bar (the
// maintainer, 2026-10-09: "can you make something like this for the week under the 5 hour but with extra info
// things"). A blank line under the title, one between the window's bar and the week (the maintainer, 2026-10-12, on Ghostty's
// block bar: "need space between the 5h line and week"; none before, 2026-10-09) and one under the week's bar; one between the calendar and the gate, whose marks a terminal that draws ┃ and ┇ edge to
// edge (Ghostty) joins into one bar (the maintainer, 2026-10-09: "I think we need a space here"). Under the week's bar, grey lines led by the mark each names: ┃ the calendar and when the week resets, ┇
// where builds pause and the gate's box, then when builds go again. A line that does not fit drops its last part;
// the box always stays. Narrow and calm (not ahead, not near the gate), two lines: the week's bar and words, then the
// gate, its box by its label (the maintainer: "I don't like the placement of the on-off button"). In Ghostty the week's
// bar is a chart with the days under it (WeekChart.tsx), and the week's name a dropdown: "Week ▾" picks the week or
// the day that holds now (DayChart.tsx; the maintainer, 2026-10-12). Under the gate, while the week's chart is drawn,
// a line for each mark it draws (weekmarks.ts), a blank line before each, then "no pause from …" last (the maintainer,
// 2026-10-14: "move it to the bottom", "and space between legend items"). With the gate on, under its line the resume
// line's: "┇ resume 60 % · gap [on]  5 % ▲▼" in green, its own box and switch (gate.ts: after a wait, builds go on only
// under it); off, "┇ resume [off]  5 % ▲▼ · builds go on at the pause line". The gate's row names its mode in a
// dropdown before its box, "gate: Pause line ▾" or "gate: Builds' budget ▾" (the builds' own budget, budget.ts: then
// the rows under the week are Budget.tsx's, mockups/usage-builds-budget "A", the gate in three rows)
import { withNext, type Room } from '../dayroom.ts'
import { CHARTS, chartOf, type Chart } from '../dayview.ts'
import type { Usage as Week } from '../model.ts'
import { aheadOf, allowedOf, behindOf, budgetOf, buildsOf, gapOf, gateOf, gateParts, resumeOf, resumeOn } from '../gate.ts'
import { TOP, WIDTH, widthOf } from '../gatebox.tsx'
import { fitParts, pad, segsWidth, width as textWidth, type ElementSeg, type Seg, type TextSeg } from '../text.ts'
import { weekTone } from '../usagebar.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { Dropdown, face } from '../ui/Dropdown.tsx'
import { Gap, Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { Painted } from '../ui/Painted.tsx'
import { goesOn, marksOf, type Mark } from '../weekmarks.ts'
import { aboutHours, climbRate, turnOf } from '../zigzag.ts'
import { budgetRows, firstOf, modeRow, type GoOn, type Row } from './Budget.tsx'
import { shownChart, weekRows } from './WeekChart.tsx'

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })

// The gate's switch and points, a Client of its own; in budget mode the builds' budget, up to 100 (a column wider)
function gateBox(u: Week): ElementSeg {
  const { Client } = drawing().el
  const budget = budgetOf(u)
  const [props, w] = budget != null ? [{ points: budget, on: u.gate_on !== false, max: TOP }, widthOf(TOP)]
    : [{ points: u.gate_points, on: u.gate_on !== false }, WIDTH]
  return { element: <Client key="gate-box" module="../gatebox.tsx" props={props} width={w} />, columns: w }
}

// The gate's modes, its row's dropdown: "gate: Pause line ▾" (`labelled`) or "Pause line ▾"
export const MODES = [{ value: 'pause', label: 'Pause line' }, { value: 'budget', label: "Builds' budget" }]
function modeDrop(u: Week, labelled: boolean, onMode?: (mode: string) => void): ElementSeg {
  const shut = { ...(labelled ? { label: 'gate' } : {}), options: MODES, value: budgetOf(u) != null ? 'budget' : 'pause' }
  return { element: <Dropdown key="u-gate-mode" {...shut} onPick={(v) => onMode?.(v)} />, columns: textWidth(face(shut)) }
}

// The resume line's switch and gap, a Client of its own, the gate's box: the gap under the pause points, up to them (the
// maintainer, 2026-10-14: "like 5% instead of 35% ... when I move the pause, resume moves with it")
function resumeBox(u: Week): Seg {
  const { Client } = drawing().el
  return { element: <Client key="resume-box" module="../gatebox.tsx" props={{ points: gapOf(u), on: resumeOn(u), max: u.gate_points }}
    width={WIDTH} />, columns: WIDTH }
}

// When builds go on after the wait that holds now: the zig-zag's time (in budget mode the next build's, budget.ts) and
// how many hours from now where the week's hours were read (weekmarks.ts), else usage.py's time while builds wait; null
// when they do not wait
function goOnOf(u: Week): GoOn | null {
  const back = u.series ? goesOn(u.series, u) : null
  return back ? { time: back.time, hours: back.hours, share: back.share, free: back.free }
    : gateOf(u).waits && u.gate_back ? { time: u.gate_back, hours: null, share: null, free: false } : null
}

// ", in about 18 h", when it is known
const inHours = (g: { hours: number | null }) => (g.hours != null ? ', in ' + aboutHours(g.hours) : '')

// What the gate does: "on pace · no pause from Sun 20:00", or "2 % ahead · builds go on about Thu 14:20, in about 18 h
// · no pause from Sun 20:00"; switched off, builds never pause. The most parts that fit `room`, the first part first
export function gateWords(u: Week, room = 99) {
  const g = goOnOf(u)
  const parts = gateParts(u, g ? 'builds go on about ' + g.time + inHours(g) : '')
  const ways = !gateOf(u).on ? ['builds never pause', 'never pause', ''] : [...parts.map((_, i) => parts.slice(0, parts.length - i).join(' · ')), '']
  return ways.find((w) => textWidth(w) <= room) || ''
}

// The pace, on the calm line and the card alike: "2 % ahead", "on pace" or "20 % behind"
const paceWords = (u: Week) => (aheadOf(u) > 0 ? aheadOf(u) + ' % ahead' : behindOf(u) > 0 ? behindOf(u) + ' % behind' : 'on pace')

// The card's: the pace; '' with no pace line
const weekPace = (u: Week) => (!u.pace ? '' : paceWords(u))

const percent = (u: Week, n: number) => (u.estimated ? '≈ ' : '') + n + ' %'

// The names' column, where both % start: 16 wide, down to one space after "5-hour window" before the week drops its pace
const nameWidth = (u: Week, w: number) => Math.max(14, Math.min(16, w - textWidth(percent(u, u.week) + (u.pace ? ' · ' + weekPace(u) : ''))))

// A line's head: its name in grey, then its % in bold, ≈ before an estimate
const head = (u: Week, name: string, n: number, col: number): Seg[] => [grey(pad(name, col)), { t: percent(u, n), b: true }]

// "5-hour window   44 % · resets 01:49"
const windowParts = (u: Week, col: number): Seg[][] =>
  [head(u, '5-hour window', u.window, col), u.window_resets && u.window_resets !== 'none open' ? [grey('resets ' + u.window_resets)] : []]

// "Week            44 % · 16 % ahead", the pace in the week's tone; `name` in place of the grey "Week"
const weekParts = (u: Week, col: number, name: Seg[]): Seg[][] =>
  [name.length ? [...name, { t: percent(u, u.week), b: true }] : head(u, 'Week', u.week, col), u.pace ? [{ t: weekPace(u), c: weekTone(u) }] : []]

// Where the card draws a chart, the week's name is the dropdown that picks it: "Week ▾" (Week, Day), then spaces to
// the % column; elsewhere none
function chartName(shown: Chart | null, col: number, onChart?: (pick: Chart) => void): Seg[] {
  if (!shown) return []
  const shut = { options: CHARTS, value: shown }
  const w = textWidth(face(shut))
  return [{ element: <Dropdown key="u-chart" {...shut} onPick={(v) => onChart?.(chartOf(v))} />, columns: w }, grey(' '.repeat(Math.max(1, col - w)))]
}

// "┃ calendar 28 % · resets Mon 07:59": the week's reset by its weekday and time, no date ("Mon 12 07:59")
const calendarParts = (u: Week): Seg[][] => [u.calendar != null ? [{ t: '┃ ', b: true }, grey('calendar ' + u.calendar + ' %')] : [],
  u.week_resets ? [grey('resets ' + u.week_resets.replace(/^(\w+) \d+ /, '$1 '))] : []]

// "┇ pause 53 % · gate [on] 25 % ▲▼": where builds pause (at 0 points the calendar's ┃ is the mark), then the box;
// off, "┇ gate [off] 25 % ▲▼ · builds never pause". The words give, the box stays. Where the row has room for it,
// the mode's dropdown in place of "gate ": "┇ pause 53 % · gate: Pause line ▾ [on] 25 % ▲▼", "gate: " giving first;
// else on a row of its own under it (modeRow)
function gateSegs(u: Week, w: number, onMode?: (mode: string) => void): Row {
  const g = gateOf(u)
  const mark: TextSeg = g.pauses && !u.gate_points ? { t: '┃ ', b: true } : { t: '┇ ', c: g.pauses ? 'warning' : 'inactive' }
  const box = gateBox(u)
  const dropped = (labelled: boolean): Seg[] => [modeDrop(u, labelled, onMode), grey(' '), box]
  const first = (ways: Seg[][]) => firstOf(w, ways.map((x) => [mark, ...x]))
  if (!g.on) {                                         // "gate " gives before "never pause" does
    const [lead, words] = ['gate ', ''].map((t) => [t, gateWords(u, w - 2 - textWidth(t) - WIDTH - 2)]).find(([, x]) => x) || ['gate ', '']
    const tail = words ? [grey('· ' + words)] : []
    return first([[...dropped(true), ...tail], [...dropped(false), ...tail], [grey(lead || ''), box, ...tail]])
  }
  const pause = g.pauses ? 'pause ' + g.pause + ' % · ' : ''
  const lead = [pause + 'gate ', pause, 'gate '].find((t) => 2 + textWidth(t) + WIDTH <= w) ?? ''
  const words = pause && lead.startsWith(pause) ? [grey(pause)] : []
  return first([[...words, ...dropped(true)], [...words, ...dropped(false)], [grey(lead), box]])
}

// "┇ resume 60 % · gap [on]  5 % ▲▼": where builds go on after a wait, then its box; off, "┇ resume [off]  5 % ▲▼ ·
// builds go on at the pause line"; with the gate on. The words give, the box stays
function resumeSegs(u: Week, w: number): Seg[] {
  if (!gateOf(u).on) return []
  const fits = (t: string) => 2 + textWidth(t) + WIDTH <= w
  if (!resumeOn(u)) {
    const after = ['· builds go on at the pause line', '· go on at the pause line', ''].find((t) => fits('resume ' + t)) ?? ''
    return [{ t: '┇ ', c: 'inactive' }, grey(fits('resume ') ? 'resume ' : ''), resumeBox(u), ...(after ? [grey(after)] : [])]
  }
  const at = u.calendar != null ? 'resume ' + (u.calendar + resumeOf(u)) + ' % · ' : 'resume '   // "gap" gives first, as "gate"
  return [{ t: '┇ ', c: 'success' }, grey([at + 'gap ', at, 'gap ', ''].find(fits) ?? ''), resumeBox(u)]
}

// While builds wait, when they go on (the maintainer, 2026-10-14: "a time estimate of how long will it take"): "builds
// go on about Thu 07:50, in about 18 h", the time in green as the chart's mark; the longest way that fits `w`
function backSegs(u: Week, w: number): Seg[] {
  const g = goOnOf(u)
  if (!g) return []
  const ways: Seg[][] = [[grey('builds go on about '), { t: g.time, c: 'success' }, ...(g.hours != null ? [grey(inHours(g))] : [])],
    [grey('builds go on about '), { t: g.time, c: 'success' }], [grey('go on about '), { t: g.time, c: 'success' }]]
  return ways.find((x) => segsWidth(x) <= w) || ways[ways.length - 1]!
}

// A mark the week's chart draws, named: "┇ runs out · at this week's usual pace, 1.5 % an hour: builds run about 6 h,
// then wait about 8 h" in red (zigzag.ts turnOf; with no gap or the resume line off "held to the pause line", with the
// gate off no turn), "┋ calendar catches up · if you use nothing more"
function markParts(m: Mark, u: Week): Seg[][] {
  if (m.kind === 'meet') return [[{ t: '┋ ', b: true }, grey('calendar catches up')], [grey('if you use nothing more')]]
  const rate = u.series ? climbRate(u.series) : null
  const pace = rate != null ? "at this week's usual pace, " + rate.toFixed(1) + ' % an hour' : ''
  const turn = u.series ? turnOf(u.series, u) : null
  const how = !gateOf(u).on ? '' : !turn ? ', held to the pause line'
    : turn.run == null ? ', under the pause line' : ': builds run ' + aboutHours(turn.run) + ', then wait ' + aboutHours(turn.wait)
  return [[{ t: '┇ ', c: 'error' }, grey('runs out')], ...(pace ? [[grey(pace + how)]] : [])]
}

// From when nothing pauses, "no pause from Sun 19:59"; in the week's last 12 h, that nothing pauses, in the words that
// fit; off, nothing
function freeParts(u: Week, w: number): Seg[][] {
  if (!gateOf(u).on) return []
  if (!u.gate_free) return u.gate_opens ? [[grey('no pause from ' + u.gate_opens)]] : []
  return [[grey(["no pause in the week's last 12 h", 'no pause in the last 12 h', 'no pause now'].find((t) => textWidth(t) <= w) || 'no pause')]]
}

// Calm: not ahead of the calendar, and not within two points of where builds pause; in budget mode, the builds not
// within two points of their line
export const calm = (u: Week) => aheadOf(u) <= 0 && (budgetOf(u) != null ? !gateOf(u).waits && buildsOf(u) < (allowedOf(u) ?? Infinity) - 2
  : u.calendar == null || u.week < u.calendar + u.gate_points - 2)

// room: the gate's room at now, for the Day view (dayroom.ts; in budget mode every view's go-on: withNext); onGateMode:
// the gate row's dropdown picked a mode
type UsageProps = { usage?: Week | null; width: number; chart?: Chart; onChart?: (pick: Chart) => void; room?: Room | null
  onGateMode?: (mode: string) => void }

export function Usage({ usage, width, chart = 'week', onChart, room = null, onGateMode }: UsageProps) {
  const iw = inside(width)
  const u = usage ? withNext(usage, room) : usage
  if (!u) {
    return (
      <BoardCard key="usage" width={width} head={<Eyebrow key="u-h" width={iw} title="Usage" fold="usage" />}>
        <Line key="u-none" width={iw} segs={[{ t: 'usage.py gave no numbers yet.', c: 'warning' }]} />
      </BoardCard>
    )
  }
  const col = nameWidth(u, iw)
  const shown = shownChart(u, chart)
  const marks = shown === 'week' && u.series ? marksOf(u.series, u).filter((m) => m.kind !== 'back') : []   // the go-on: u-back says it
  const free = freeParts(u, iw)
  const resume = resumeSegs(u, iw)
  const gate = gateSegs(u, iw, onGateMode)
  const line = (key: string, parts: Seg[][]) => (parts.some((p) => p.length) ? [<Line key={key} width={iw} segs={fitParts(parts, iw)} />] : [])
  const top = [<Gap key="u-gap" />, <Line key="u-win" width={iw} segs={fitParts(windowParts(u, col), iw)} />,
    <Painted key="window" columns={iw} draw={{ kind: 'mini', fraction: u.window / 100 }} />, <Gap key="u-gap-win" />,
    <Line key="u-week" width={iw} segs={fitParts(weekParts(u, col, chartName(shown, col, onChart)), iw)} />, ...weekRows(u, iw, chart, room),
    <Gap key="u-gap-week" />]
  if (budgetOf(u) != null) {                           // the builds' own budget: Budget.tsx's rows
    return (
      <BoardCard key="usage" width={width} head={<Eyebrow key="u-h" width={iw} title="Usage" fold="usage" />}>
        {top}
        {budgetRows(u, iw, { box: gateBox(u), mode: (labelled) => modeDrop(u, labelled, onGateMode), goOn: goOnOf(u),
          calendar: calendarParts(u), free, charted: shown === 'week' })}
      </BoardCard>
    )
  }
  const back = backSegs(u, iw)
  return (
    <BoardCard key="usage" width={width} head={<Eyebrow key="u-h" width={iw} title="Usage" fold="usage" />}>
      {top}
      {line('u-cal', calendarParts(u))}
      {calendarParts(u).some((p) => p.length) ? [<Gap key="u-gap-cal" />] : []}
      <Line key="u-gate" width={iw} segs={gate.segs} />
      {gate.inline ? [] : modeRow(iw, (labelled) => modeDrop(u, labelled, onGateMode))}
      {back.length ? [<Line key="u-back" width={iw} segs={back} />] : []}
      {resume.length ? [<Gap key="u-gap-resume" />, <Line key="u-resume" width={iw} segs={resume} />] : []}
      {marks.flatMap((m) => [<Gap key={'u-gap-' + m.kind} />, ...line('u-' + m.kind, markParts(m, u))])}
      {(marks.length || resume.length) && free.length ? [<Gap key="u-gap-free" />] : []}
      {line('u-free', free)}
    </BoardCard>
  )
}

// The calm week in one line: its bar, %, pace, the calendar and where builds pause (with points); the words first, the
// bar the rest
export function UsageLine({ usage: u, width }: { usage: Week; width: number }) {
  const g = gateOf(u)
  const words: TextSeg[] = [{ t: '  ' + u.week + ' %', b: true }, { t: '  ' + paceWords(u), c: weekTone(u) },
    { t: (u.calendar != null ? ' · calendar ' + u.calendar + ' %' : '') + (g.pauses && u.gate_points > 0 ? ' · pause at ' + g.pause + ' %' : ''), c: 'inactive' }]
  const bar = Math.max(8, Math.min(30, width - 8 - segsWidth(words)))
  return <BoardLine key="usage" width={width}
    segs={[{ t: pad('USAGE', 8), d: true, b: true }, { key: 'week', columns: bar, draw: { kind: 'usage', usage: u } }, ...words]} />
}

export function GateLine({ usage: u, width, onGateMode }: { usage: Week; width: number; onGateMode?: (mode: string) => void }) {
  const [box, mode] = [gateBox(u), modeDrop(u, false, onGateMode)]
  return <BoardLine key="u-gate" width={width} segs={[{ t: pad('GATE', 8), d: true, b: true }, box, mode, grey(' '),
    { t: gateWords(u, width - 8 - box.columns - mode.columns - 3), c: 'inactive' }]} />
}
