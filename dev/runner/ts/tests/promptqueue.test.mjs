// The prompts name the queue folders (dev/queue/<lane>/), never the old WORK.md lists or dev/tests-work.md
// (the maintainer, 2026-10-26: the lists moved to one item file each).
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/promptqueue.test.mjs
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { buildPrompt, planPrompt } from '../buildloop.ts'
import { sweepPrompt } from '../docsweep.ts'
import { triagePrompt } from '../errorsloop.ts'
import { groomPrompt } from '../groom.ts'
import { planPrompt as toolsPlanPrompt } from '../toolsloop.ts'

const read = (name) => readFileSync(new URL(`../../${name}`, import.meta.url), 'utf8')
const OLD = /one place down|tests-work\.md|\(in order\)|WORK\.md's (Queue|Bugs|Done|"##)|under "?Waiting for the maintainer|In progress, Waiting for the maintainer|work\.md \(its intro\)/
const PART = '/s/items/app-x.item'

test('no prompt names the old lists or "one place down"', () => {
  const texts = ['prompt.md', 'prompt-plan.md', 'prompt-cloud-app.md', 'prompt-tools.md'].map(read)
  for (const lane of ['', 'bugs', 'testfix']) {
    texts.push(buildPrompt('P', 'b', '/w/pr-watch-work/dev', lane, false, 'X.', PART))
    texts.push(planPrompt('P', 'b', '/w/pr-watch-work/dev', lane, '/t/p.md', '', 'X.'))
  }
  texts.push(toolsPlanPrompt('P', '/w', 'b', 'abc1234', '/t/p.md', '', 'X.'))
  texts.push(groomPrompt('/t', '/r', 'queues', ['N.']), groomPrompt('/t', '/r', 'tools', ['N.']))
  texts.push(triagePrompt('/t', '/r', '[]'))
  texts.push(sweepPrompt('/t', '/r', false, { from: 'v1.2.0', upto: 'v1.3.1' }))
  for (const text of texts) assert.doesNotMatch(text, OLD)
})

test('a build is told where to write a part built', () => {
  const p = buildPrompt('P', 'b', '/w/pr-watch-work/dev', '', false, 'X.', PART)
  assert.ok(p.includes(PART))
  assert.match(p, /Part N built/)
  assert.doesNotMatch(buildPrompt('P', 'b', '/w/pr-watch-work/dev', 'testfix', false, 'X.'), /Part N built/)
})
