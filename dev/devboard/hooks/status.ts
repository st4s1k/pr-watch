// The one line under the prompt (it takes no colour): the same words as the pane, a stop or a pause first. Pure, no $.
import { byYou, byYouWords, finished } from './finished.ts'
import { roomWait } from './gate.ts'
import type { BoardData, Stage } from './model.ts'
import { cut, plainBar, shortTest } from './text.ts'

const amount = (x: Stage) => x.value + (/^of /.test(x.unit) ? '/' + x.unit.slice(3) : x.unit ? ' ' + x.unit : '')

export function statusLine(d: BoardData) {
  const r = d.runner
  if (d.stop) return d.stop.ended ? '■ stopped by you at ' + d.stop.ended + ' · press Start to go on'
    : '■ stopping ' + (d.stop.how === 'now' ? 'now' : 'after the current items') + (d.stop.waits ? ' · waits for ' + cut(d.stop.waits, 60) : '')
  if (!r.running && finished(r.stopped)) return '✓ done: the queue is empty'
  if (!r.running && byYou(r.stopped)) return '■ ' + byYouWords(r.stopped) + ' · press Start to go on'
  if (!r.running) {
    const s = r.stopped || {}
    const failed = (d.failing || [])[0]
    return '✕ runner stopped: ' + cut(s.item || 'no item', 45) + ', ' + cut(failed ? shortTest(failed.test) : s.why || 'see /devboard', 50)
  }
  const parts = d.pause ? [d.pause.by === 'you' ? '‖ paused by you' : '‖ paused: no network']
    : r.paused ? ['◐ ' + roomWait(r.paused)]
    : r.stopping ? ['‖ stops after this item'] : []
  const f = d.flight
  const run = f && f.stages.find((x) => x.state === 'running')
  if (f && run) {
    parts.push(run.name.toLowerCase() + ' ' + plainBar(run.fraction || 0, 10) + ' ' + amount(run))
    if (run.failed) parts.push(run.failed + ' failed')
    if (f.release_eta && run.name !== 'Release') parts.push('release ~' + f.release_eta)
  } else if (f) {
    const at = f.stages.find((x) => x.state !== 'done') || f.stages[f.stages.length - 1]
    if (at) parts.push(at.name.toLowerCase() + ' ' + (at.state === 'failed' ? '✕ ' : '') + at.detail)
  } else parts.push('idle')
  const bf = d.bugs && d.bugs.flight
  const brun = bf && bf.stages.find((x) => x.state === 'running')
  const br = d.bugs && d.bugs.runner
  if (br && br.state === 'stopped') parts.push('✕ bug runner stopped')
  else if (brun) parts.push('bug ' + brun.name.toLowerCase() + ' ' + amount(brun))
  const j = d.tests_job
  if (j && j.state === 'running') parts.push('tests ' + j.tag + ' ' + (j.minutes != null ? j.minutes + (j.expected ? '/~' + j.expected : '') + ' min' : 'running'))
  else if (j && j.state === 'off') parts.push('tests job off')
  else if (j && j.result === 'failed') parts.push(j.tag + ' tests failed')
  if (d.usage) parts.push('week ' + d.usage.week + ' %')
  return parts.join(' · ')
}
