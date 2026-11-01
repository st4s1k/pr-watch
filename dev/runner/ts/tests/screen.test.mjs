// Nothing on the maintainer's screen (runner/ts/screen.ts): the rule every runner session gets says what it may not
// do and what to do instead; the --settings hand each Bash or Monitor command to the tools' screen guard
// (run-queue.sh screenguard). The guard itself (runner/ts/screenguard.ts): it refuses a command that names NSWindow or
// NSApplication, or runs open or osascript, with exit 2 and the reason on stderr; it lets the headless browser,
// pictures/shoot.py and every other command through, "open" said as a word too (gh's --state open, a commit message, a
// heredoc's text, a comment) and PR Watch's fake osascript as a file. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { guardSettings, SCREEN_RULE } from '../screen.ts'
import { guard } from '../screenguard.ts'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

test('the rule: no window, no app, no open, no osascript, no NSWindow; the headless browser; a note; not /tmp', () => {
  for (const said of ['no window and no app', 'No `open`', 'no osascript that shows anything',
    'no NSApplication or NSWindow', 'tests/browser.py', 'pictures/shoot.py', 'only with --no-open',
    'write it down as a note for the maintainer',
    'scratchpad', 'never in /tmp', 'use the Read, Grep and Edit tools', '2026-10-07', '"caught me off guard"']) {
    assert.ok(SCREEN_RULE.includes(said), said)
  }
})

test("the settings: one PreToolUse hook on Bash and Monitor running the tools' screen guard", () => {
  assert.deepEqual(JSON.parse(guardSettings('/Users/me/code/pr-watch/dev')), { hooks: { PreToolUse: [{
    matcher: 'Bash|Monitor', hooks: [{ type: 'command',
      command: "'/Users/me/code/pr-watch/dev/run-queue.sh' screenguard" }] }] } })
  const odd = JSON.parse(guardSettings("/tmp/it's here")).hooks.PreToolUse[0].hooks[0].command
  assert.equal(odd, "'/tmp/it'\\''s here/run-queue.sh' screenguard")
})

// The guard on one tool call (runner/ts/screenguard.ts): its refusal, '' when it runs
const guarded = (command, tool = 'Bash') =>
  guard({ session_id: 's1', hook_event_name: 'PreToolUse', tool_name: tool, tool_input: { command } })

test('the guard: open is refused wherever it runs', () => {
  for (const command of ['open -a Safari page.html', 'open /tmp/ringprobe/shot.png', 'open .', 'open https://x.test',
    'cd out && open index.html', 'ls; open a.png', '/usr/bin/open a.html', 'echo $(open a.html)',
    'ls *.png | xargs open', 'xargs -n 1 open < list', 'if true; then open a.html; fi',
    'make\nopen a.html', "bash -c 'open a.html'", 'sh -lc "open a.html"', "eval 'open a.html'",
    'X=1 open a.html', 'env X=1 open a.html', 'if open a.html; then :; fi', '! open a.html',
    "cat > a.html <<'EOF'\n<p>x</p>\nEOF\nopen a.html"]) {
    assert.ok(guarded(command).startsWith("Refused: open can put a window or an app on the maintainer's screen"), command)
  }
})

test('the guard: a docker run or create of a session is refused, linux-test and a docker word in text go through', () => {
  for (const command of ['docker run --rm rust cargo test', 'cd x && docker run -it myoung34/github-runner', 'sudo docker create foo']) {
    assert.match(guarded(command), /^Refused: a build session starts no container of its own.*run-queue\.sh linux-test/, command)
  }
  for (const command of ['run-queue.sh linux-test ../x', 'docker ps', 'git commit -m "no docker run here"', 'grep -n docker run.sh']) {
    assert.equal(guarded(command), '', command)
  }
})

test('the guard: osascript is refused where it runs, its fake as a file goes through', () => {
  assert.match(guarded("osascript -e 'display dialog \"hi\"'"), /^Refused: osascript can put a window/)
  assert.match(guarded("/usr/bin/osascript -e 'beep'"), /^Refused: osascript/)
  assert.match(guarded("cat > s.sh <<'EOF'\nx\nEOF\nbash -c 'osascript s.scpt'"), /^Refused: osascript/)
  for (const command of ['git add bin/prwatch.py tests/noscreen/osascript', 'chmod +x tests/fake-gh/osascript',
    'git diff -- tests/fake-gh/osascript', 'grep -rn osascript tests/']) assert.equal(guarded(command), '', command)
})

test('the guard: naming NSWindow or NSApplication is refused, a probe written by cat too', () => {
  const probe = "cat > probe.swift <<'EOF'\nimport AppKit\nlet w = NSWindow(contentRect: .zero, styleMask: [], " +
    "backing: .buffered, defer: false)\nEOF\nswiftc probe.swift"
  assert.ok(guarded(probe).startsWith('Refused: this command names NSWindow'))
  assert.ok(guarded("swift -e 'NSApplication.shared.run()'").includes('names NSApplication'))
  assert.ok(guarded('grep -rn NSWindow app/').includes('use the Read, Grep and Edit tools'))
  assert.ok(guarded('grep -rn NSWindow app/').includes('write the message with the Write tool into your scratchpad'))
})

test('the guard: the headless browser, shoot.py and open said as a word go through', () => {
  for (const command of ['python3 tests/browser.py shot dashboard/index.html /x/shot.png',
    '/usr/bin/python3 pictures/shoot.py devboard 120', 'gh pr list --state open', 'git log --grep open --oneline',
    'openssl rand -hex 4', 'git commit -m "The Log button; open the pane"', "grep -rn 'def open' runner/",
    "git commit -F - <<'EOF'\nThe board's pane\nopen a file by hand\nEOF", 'echo hi  # open later', 'npm run open',
    'swift build  # then open it by hand', 'echo time open', "python3 -c \"import os; open('f').read()\"",
    'git -c core.pager=cat log --grep open']) assert.equal(guarded(command), '', command)
})

test('the hook: Monitor is guarded too; another tool, or input it cannot read, goes through; refused is exit 2', () => {
  assert.notEqual(guarded('open a.html', 'Monitor'), '')
  assert.equal(guarded('open a.html', 'Read'), '')
  for (const odd of [undefined, [], { tool_input: null }, { tool_input: 'open a' }]) assert.equal(guard(odd), '')
  const hook = (input) => spawnSync(process.execPath, ['--no-warnings', CLI, 'screenguard'], { input, encoding: 'utf8' })
  const refused = hook(JSON.stringify({ tool_name: 'Bash', tool_input: { command: 'open a.html' } }))
  assert.equal(refused.status, 2)
  assert.match(refused.stderr, /^Refused: open can put a window/)
  assert.deepEqual([hook('not json').status, hook('{"tool_input": {"command": "ls"}}').status], [0, 0])
})
