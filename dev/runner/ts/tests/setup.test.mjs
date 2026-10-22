// dev/setup.sh hooks: the dev session's hooks in the clone's .claude/settings.local.json, the usage gate before a
// workflow, the session size reminder and resume after /clear, each run as run-queue.sh <tool>; a hook of ours
// already there (its Python file before the dev side was TypeScript, or from another folder) replaced in its place,
// none doubled, a hook of yours kept; the runner's commands allowed once; run again, it changes nothing and says so.
// A copy of setup.sh in a temp clone, a temp HOME; never the real ~/.claude. It was devboard/tests/test_setup.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, realpathSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { cleanEnv, read, TOOLS, write } from './homekit.mjs'

test('hooks: ours replace the old ones in their place, none doubled, yours kept; run again it changes nothing', (it) => {
  const top = realpathSync(mkdtempSync(join(tmpdir(), 'setup.')))
  it.after(() => rmSync(top, { recursive: true, force: true }))
  const clone = join(top, 'src', 'pr-watch')
  const t = join(clone, 'dev')
  mkdirSync(join(clone, '.git'), { recursive: true }) // a clone's own folder
  cpSync(join(TOOLS, 'setup.sh'), join(t, 'setup.sh'))
  const file = join(clone, '.claude', 'settings.local.json')
  const old = '/somewhere/old/pr-watch/dev'
  write(file, JSON.stringify({
    hooks: {
      PreToolUse: [{ matcher: 'Workflow', hooks: [{ type: 'command', command: `/usr/bin/python3 ${old}/usage/usage.py --gate`,
        timeout: 60 }] }],
      UserPromptSubmit: [{ hooks: [{ type: 'command', command: 'echo mine' }] },
        { hooks: [{ type: 'command', command: `/usr/bin/python3 ${old}/hooks/session-size-reminder.py`, timeout: 10 }] }],
    },
    permissions: { allow: [`Bash(${t}/run-queue.sh:*)`] },
  }, null, 2))
  const setup = () => spawnSync('/bin/bash', [join(t, 'setup.sh'), 'hooks'], { encoding: 'utf8',
    env: { ...cleanEnv(), HOME: join(top, 'home') } })
  const ran = setup()
  assert.equal(ran.status, 0, ran.stdout + ran.stderr)
  const settings = JSON.parse(read(file))
  const hook = (event, i = 0) => settings.hooks[event][i]
  assert.deepEqual(hook('PreToolUse'), { matcher: 'Workflow', hooks: [{ type: 'command', command: `${t}/run-queue.sh usage --gate`,
    timeout: 120 }] })
  assert.deepEqual(settings.hooks.UserPromptSubmit.map((e) => e.hooks[0].command), ['echo mine',
    `${t}/run-queue.sh session-size-reminder`])   // yours kept, ours in the old one's place
  assert.deepEqual(hook('SessionStart'), { matcher: 'clear', hooks: [{ type: 'command',
    command: `${t}/run-queue.sh resume-after-clear`, timeout: 10 }] })
  assert.deepEqual(settings.permissions.allow, [`Bash(${t}/run-queue.sh:*)`, `Edit(${t}/**)`])
  const before = read(file)
  const again = setup()
  assert.equal(again.status, 0, again.stdout + again.stderr)
  assert.ok(again.stdout.includes('\n  there\n'), again.stdout)
  assert.equal(read(file), before)
})
