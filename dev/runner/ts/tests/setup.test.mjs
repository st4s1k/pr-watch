// dev/setup.sh hooks: the dev session's hooks in the clone's .claude/settings.local.json, the usage gate before a
// workflow, the session size reminder and the open topics at a new chat, each run as run-queue.sh <tool>, and the settle mod
// (its old Stop hook, prw-dev settle stop, is dropped); a hook of ours already there (its Python file before the dev side was
// TypeScript, or from another folder) replaced in its place, none doubled, a hook of yours kept; the runner's
// commands allowed once; run again, it changes nothing and says so.
// A copy of setup.sh in a temp clone, a temp HOME; never the real ~/.claude. It was devboard/tests/test_setup.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readlinkSync, realpathSync, rmSync, utimesSync } from 'node:fs'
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
        { hooks: [{ type: 'command', command: `/usr/bin/python3 ${old}/hooks/session-size-reminder.py`, timeout: 10 }] },
        { hooks: [{ type: 'command', command: `${old}/board-window/target/release/prw-dev topics prompt ${old}`, timeout: 5 }] }],
      Stop: [{ hooks: [{ type: 'command', command: `SETTLE_SENT=/x ${old}/board-window/target/release/prw-dev settle stop ${old}`,
        timeout: 10 }] }],
      SessionStart: [{ matcher: 'clear', hooks: [{ type: 'command', command: `${old}/run-queue.sh resume-after-clear`, timeout: 10 }] }],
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
  assert.deepEqual(hook('PreToolUse', 1), { matcher: 'Bash|Glob|Edit|Write|Agent|AskUserQuestion|SendMessage', hooks: [{ type: 'command',
    command: `${t}/board-window/target/release/dev-guard`, timeout: 10 }] })
  const prompt = settings.hooks.UserPromptSubmit.map((e) => e.hooks[0].command)
  assert.deepEqual(prompt.slice(0, 2), ['echo mine', `${t}/run-queue.sh session-size-reminder`])   // yours kept, ours in the old one's place
  assert.ok(prompt[2].startsWith("echo 'Topic check:") && prompt.length === 3, prompt.join('\n'))   // no topics prompt hook: a prompt never renames the chat
  assert.deepEqual(hook('SessionStart'), { matcher: 'startup|clear', hooks: [{ type: 'command',
    command: `${t}/board-window/target/release/prw-dev topics start ${t}`, timeout: 10 }] })
  assert.deepEqual(settings.hooks.Stop, [{ hooks: [{ type: 'command',
    command: `${t}/board-window/target/release/dev-open-question`, timeout: 10 }] }])   // the old settle Stop hook is gone
  assert.deepEqual(settings.enabledPlugins, { 'settle-mod@pr-watch-tools': true })
  assert.deepEqual(settings.extraKnownMarketplaces['pr-watch-tools'], { source: { source: 'directory', path: t } })
  assert.deepEqual(settings.permissions.allow, [`Bash(${t}/run-queue.sh:*)`, `Edit(${t}/**)`])
  const before = read(file)
  const again = setup()
  assert.equal(again.status, 0, again.stdout + again.stderr)
  assert.ok(again.stdout.includes('\n  there\n'), again.stdout)
  assert.equal(read(file), before)
})

test('board: each folder of dev/skills/ is linked into the clone\'s .claude/skills; run again it changes nothing', (it) => {
  const top = realpathSync(mkdtempSync(join(tmpdir(), 'setup.')))
  it.after(() => rmSync(top, { recursive: true, force: true }))
  const clone = join(top, 'src', 'pr-watch')
  const t = join(clone, 'dev')
  mkdirSync(join(clone, '.git'), { recursive: true })
  mkdirSync(join(t, 'devboard'), { recursive: true })
  for (const name of ['ux-check', 'progress']) write(join(t, 'skills', name, 'SKILL.md'), name)
  write(join(clone, '.claude', 'skills', 'mine', 'SKILL.md'), 'a folder of its own, not in dev/skills')
  write(join(clone, '.claude', 'skills', 'progress', 'SKILL.md'), 'a stale copy')
  utimesSync(join(clone, '.claude', 'skills', 'progress', 'SKILL.md'), 1e9, 1e9)   // older than dev/skills' file
  write(join(clone, '.claude', 'skills', 'progress', 'extra.md'), 'only in the copy: kept')
  cpSync(join(TOOLS, 'setup.sh'), join(t, 'setup.sh'))
  cpSync(join(TOOLS, 'runner', 'ts.sh'), join(t, 'runner', 'ts.sh'))
  const setup = () => spawnSync('/bin/bash', [join(t, 'setup.sh'), 'board'], { encoding: 'utf8',
    env: { ...cleanEnv(), HOME: join(top, 'home') } })
  const ran = setup()
  const skills = join(clone, '.claude', 'skills')
  assert.equal(readlinkSync(join(skills, 'ux-check')), join(t, 'skills', 'ux-check'), ran.stdout + ran.stderr)
  assert.equal(readlinkSync(join(skills, 'progress')), join(t, 'skills', 'progress'), ran.stdout)   // the copy is now a link
  assert.equal(read(join(t, 'skills', 'progress', 'SKILL.md')), 'progress')   // dev/skills' newer text stays
  assert.equal(read(join(t, 'skills', 'progress', 'extra.md')), 'only in the copy: kept')
  assert.equal(read(join(skills, 'mine', 'SKILL.md')), 'a folder of its own, not in dev/skills')
  const second = setup()
  assert.equal(readlinkSync(join(skills, 'progress')), join(t, 'skills', 'progress'), second.stdout)
  assert.ok(second.stdout.includes(`skill: ${join(skills, 'ux-check')} -> `), second.stdout)   // already right: said so
  assert.ok(second.stdout.includes(`skill: ${join(skills, 'progress')} -> ${join(t, 'skills', 'progress')}\n`), second.stdout)
  assert.equal(second.stdout.includes('merged'), false, second.stdout)   // a second run changes nothing
})

test('board: a real skill folder in the clone moves into dev/skills when it has none there', (it) => {
  const top = realpathSync(mkdtempSync(join(tmpdir(), 'setup.')))
  it.after(() => rmSync(top, { recursive: true, force: true }))
  const clone = join(top, 'src', 'pr-watch')
  const t = join(clone, 'dev')
  mkdirSync(join(clone, '.git'), { recursive: true })
  mkdirSync(join(t, 'devboard'), { recursive: true })
  mkdirSync(join(t, 'skills'), { recursive: true })
  write(join(clone, '.claude', 'skills', 'ux-check', 'SKILL.md'), 'mine')
  cpSync(join(TOOLS, 'setup.sh'), join(t, 'setup.sh'))
  cpSync(join(TOOLS, 'runner', 'ts.sh'), join(t, 'runner', 'ts.sh'))
  spawnSync('/bin/bash', [join(t, 'setup.sh'), 'board'], { encoding: 'utf8', env: { ...cleanEnv(), HOME: join(top, 'home') } })
  assert.equal(read(join(t, 'skills', 'ux-check', 'SKILL.md')), 'mine')
  assert.equal(readlinkSync(join(clone, '.claude', 'skills', 'ux-check')), join(t, 'skills', 'ux-check'))
})

test('macos: a slow first start says the Developer Tools line with the time, a fast one says nothing to do', (it) => {
  const top = realpathSync(mkdtempSync(join(tmpdir(), 'setup.')))
  it.after(() => rmSync(top, { recursive: true, force: true }))
  const clone = join(top, 'src', 'pr-watch')
  mkdirSync(join(clone, '.git'), { recursive: true })
  cpSync(join(TOOLS, 'setup.sh'), join(clone, 'dev', 'setup.sh'))
  const run = (ms) => spawnSync('/bin/bash', [join(clone, 'dev', 'setup.sh'), 'macos'], { encoding: 'utf8',
    env: { ...cleanEnv(), HOME: join(top, 'home'), PRW_FIRST_START_MS: ms, PRW_FIRST_START_TMUX_MS: '50' } })
  const slow = run('4200')
  assert.equal(slow.status, 0, slow.stdout + slow.stderr)
  assert.match(slow.stdout, /before it starts \(4 s\): add your terminal under System Settings › Privacy & Security › Developer Tools/)
  const fast = run('130')
  assert.equal(fast.status, 0)
  assert.doesNotMatch(fast.stdout, /Developer Tools/)
  const tm = (t) => spawnSync('/bin/bash', [join(clone, 'dev', 'setup.sh'), 'macos'], { encoding: 'utf8',
    env: { ...cleanEnv(), HOME: join(top, 'home'), PRW_FIRST_START_MS: '100', PRW_FIRST_START_TMUX_MS: t } })
  assert.match(tm('3000').stdout, /runners' tmux waits 3 s for a new program: list .*Developer Tools/)
  assert.match(tm('90').stdout, /start at once in the runners' tmux/)
})
