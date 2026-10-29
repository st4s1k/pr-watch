// The logs table (devboard/hooks/reader/logtable.ts): every state/ log a source writes is listed, so a log added later
// follows the daily rule; the keep days and the archive names. Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/logtable.test.mjs
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { archiveName, dayOf, expired, keepDays, pastNames, unlisted } from '../../../devboard/hooks/reader/logtable.ts'

const DEV = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..')

test('every state log is listed', () => {
  const files = execFileSync('git', ['-C', DEV, 'ls-files', '.'], { encoding: 'utf8' }).split('\n')
    .filter((p) => p && !p.startsWith('queue/') && !/(^|\/)tests\//.test(p) && !p.startsWith('devboard/plugin-types/'))
  const bad = files.flatMap((p) => {
    let text = ''
    try {
      text = readFileSync(join(DEV, p), 'utf8')
    } catch { /* a binary or a removed file */ }
    return unlisted(text).map((n) => `${p}: ${n}`)
  })
  assert.deepEqual(bad, [])
})

test('an unlisted log fails; a listed one does not', () => {
  assert.deepEqual(unlisted("join(f.s, 'new.log')"), ['new.log'])
  assert.deepEqual(unlisted('tail -f state/other.log; state/queue.log; join(s, \'live.log\')'), ['other.log'])
})

test('the keep days: 7 to 365 whole, else 7', () => {
  assert.deepEqual([undefined, {}, { keepLogsDays: 10 }, { keepLogsDays: 3 }, { keepLogsDays: 7.5 }, { keepLogsDays: '9' }, { keepLogsDays: 400 }].map(keepDays),
    [7, 7, 10, 7, 7, 7, 7])
})

test('archive names, their days, and what is kept or expired', () => {
  assert.equal(archiveName('queue.log', '2026-10-28'), 'queue-2026-10-28.log')
  assert.deepEqual(['queue-2026-10-28.log', 'queue-2026-10-28.log.gz', 'queue.log'].map(dayOf), ['2026-10-28', '2026-10-28', null])
  const files = ['queue-2026-10-22.log.gz', 'queue-2026-10-21.log.gz', 'queue-2026-10-28.log', 'junk']
  assert.deepEqual(pastNames(files, '2026-10-29', 7), ['queue-2026-10-22.log.gz', 'queue-2026-10-28.log'])
  assert.deepEqual(expired(files, '2026-10-29', 7), ['queue-2026-10-21.log.gz'])
})
