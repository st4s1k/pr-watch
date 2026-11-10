// The test rule is written once: WORK.md's "### Tests" section, pasted into the build prompt by code
// (runner/ts/testrules.ts); no code reads the old .test-later switch.
import assert from 'node:assert/strict'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { testsSection } from '../testrules.ts'

const at = (path) => new URL(`../../../${path}`, import.meta.url)

test('testsSection takes the Tests section up to the next heading', () => {
  const md = '## Rules\n\n### How to build\n\n- a\n\n### Tests\n\n- first\n- second\n\n### Commit and push\n\n- c\n'
  assert.equal(testsSection(md), '### Tests\n\n- first\n- second')
  assert.equal(testsSection('## Rules\n\n### How to build\n\n- a\n'), '')
  assert.equal(testsSection('### Tests\n- last\n'), '### Tests\n- last')
})

test("WORK.md has a Tests section with the lanes' rules", () => {
  const s = testsSection(readFileSync(at('../WORK.md'), 'utf8'))
  assert.match(s, /fully covered/)
  assert.match(s, /Write no page test/)
  assert.match(s, /a page test only where a control is pressed/)
  assert.doesNotMatch(s, /look line gets its component or page test/)
})

test('no code reads .test-later', () => {
  const files = ['run-queue.sh', 'setup.sh']
  for (const f of readdirSync(at('runner/ts')).filter((n) => /\.(ts|mjs)$/.test(n))) files.push(`runner/ts/${f}`)
  for (const f of files) assert.doesNotMatch(readFileSync(at(f), 'utf8'), /test-later/, f)
  assert.equal(existsSync(at('defaults/.test-later')), false)
})
