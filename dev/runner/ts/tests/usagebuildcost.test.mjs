// usage/buildcost.mjs: a build's own time and cost, its transcript and its agents'; a build that follows plan sessions or
// took over from failed builds counts them too, the sessions its .how names on the 4th and 5th lines (runner/ts/session.ts;
// specs/plan-build-split.md). A temp folder with made-up transcripts: nothing real is read.
//   node --test runner/ts/tests/usagebuildcost.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { buildCosts } from '../../../usage/buildcost.mjs'
import { tempDir } from './tempdir.mjs'

const write = (path, text) => {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, text)
}

const reply = (n, output) => JSON.stringify({ timestamp: `2026-10-15T09:0${n}:00Z`, requestId: `r${n}`,
  message: { id: `m${n}`, model: 'claude-opus-5-5', usage: { output_tokens: output } } }) + '\n'

test("the plan and the failed build named in the .how count in the build's cost", (it) => {
  const home = tempDir(it, 'buildcost')
  const tools = join(home, 'pr-watch', 'dev')
  const project = join(home, '.claude', 'projects', join(home, 'pr-watch').replace(/[^A-Za-z0-9]/g, '-'))
  for (const [sid, output] of [['p1', 1000000], ['f1', 2000000], ['b1', 4000000]]) write(join(project, sid + '.jsonl'), reply(1, output))   // a plan, a failed build, the retry
  for (const [name, sid] of [['20261015-090000-plan', 'p1'], ['20261015-091000-build', 'f1'], ['20261015-092000-build', 'b1']]) {
    write(join(tools, 'sessions', name + '.txt'), 'READY abc item\n')
    write(join(tools, 'sessions', name + '.txt.sid'), sid + '\n')
  }
  const costs = (how) => {
    write(join(tools, 'sessions', '20261015-092000-build.txt.how'), how)
    return buildCosts(tools, project, '20261015-0920').map((line) => Number(/main +([\d.]+) M/.exec(line)[1]))
  }
  const alone = costs('build · opus · high · workflows off\nrunner\nqueue\n')
  assert.equal(alone.length, 1)
  const named = costs('retry · opus · high · workflows off\nrunner\nqueue\n20261015-090000-plan.txt\n20261015-091000-build.txt\n')
  assert.ok(Math.abs(named[0] - (alone[0] * 7) / 4) < 0.05)              // 4 + 1 + 2 million tokens' units
  const planOnly = costs('build · opus · high · workflows off\nrunner\nqueue\n20261015-090000-plan.txt\n\n')
  assert.ok(Math.abs(planOnly[0] - (alone[0] * 5) / 4) < 0.05)
  const gone = costs('build · opus · high · workflows off\nrunner\nqueue\n20261015-000000-plan.txt ../x\n')
  assert.deepEqual(gone, alone)                                           // a session gone, or no name: nothing
})

test('a line says the stamp, the model, the how, the minutes, the main and agents units and the result', (it) => {
  const home = tempDir(it, 'buildcost')
  const tools = join(home, 'dev')
  const project = join(home, 'project')
  write(join(project, 'b1.jsonl'), reply(1, 200000) + reply(5, 200000))
  write(join(project, 'b1', 'subagents', 'agent-a.jsonl'), reply(3, 100000))
  write(join(tools, 'sessions', '20261015-092000-build.txt'), 'READY abc The item title\n')
  write(join(tools, 'sessions', '20261015-092000-build.txt.sid'), 'b0\nb1\n')
  write(join(tools, 'sessions', '20261015-092000-build.txt.how'), 'build · opus · high · workflows off\nrunner\nqueue\n')
  assert.deepEqual(buildCosts(tools, project, '20261015'), ['20261015-092000 runner build · opus · high · workflows off  ' +
    '  4 min  main  2.00 M  sub  0.50 M (1 files)  The item title'])
})
