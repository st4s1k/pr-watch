// The cloud build's world (runner/ts/cloud.ts), read and written for real: the lane's cloud setting
// (run-queue.sh settings <lane> --cloud, read in-process), the lane's note (prompt-cloud.md for the tools, prompt-cloud-app.md for the app
// runners), `claude --cloud` in the clone, the cloud's branch on origin (git ls-remote), taken into the item's branch
// and deleted from origin once landed or parked.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join } from 'node:path'
import { startedOf } from './cloud.ts'
import { settingsAt } from './tools/settings.mjs'
import { git, gitOk, ownEnv, quietGit, readText } from './world.mjs'

const START_WAIT = 300                              // seconds `claude --cloud` has to say its session
const TMUX = (name) => ['-L', `pr-watch-cloud-${name}`]    // a tmux server per start: its session gets this env, and no two starts share one
const BIN_DIRS = ['/opt/homebrew/bin', '/usr/local/bin', '/usr/bin', '/bin', join(homedir(), '.local', 'bin')]    // fixed folders, never the PATH
const bin = (name) => BIN_DIRS.map((d) => join(d, name)).find((p) => existsSync(p)) ?? name    // a program's full path
const EXIT = '__cloud_exit '                        // the line the window prints once claude has ended
// `claude --cloud <task>` in <cwd>, with <env> exactly: a terminal it needs (it refuses to start without one: "--cloud
// requires an interactive terminal"), so it runs in a throwaway tmux window, read until it shows its link or ends, then
// closed (it stays open after the link). No tmux (a Linux VM): run plainly. What it printed, and its exit status.
function claudeCloud(task, cwd, env) {
  const [TMUX_BIN, CLAUDE_BIN, SLEEP_BIN] = ['tmux', 'claude', 'sleep'].map(bin)
  if (spawnSync(TMUX_BIN, ['-V']).status !== 0) {
    const ran = spawnSync(CLAUDE_BIN, ['--cloud', task], { cwd, encoding: 'utf8', env, timeout: START_WAIT * 1000,
      stdio: ['ignore', 'pipe', 'pipe'] })
    return { out: `${ran.stdout ?? ''}\n${ran.stderr ?? ''}`, status: ran.status, error: ran.error }
  }
  const dir = mkdtempSync(join(tmpdir(), 'cloud-start-'))
  const q = (v) => `'${v.replaceAll("'", "'\\''")}'`
  writeFileSync(join(dir, 'task'), task)
  writeFileSync(join(dir, 'start.sh'), [
    'unset $(compgen -e)',
    ...Object.entries(env).filter(([k]) => /^[A-Za-z_]\w*$/.test(k)).map(([k, v]) => `export ${k}=${q(v ?? '')}`),
    `cd -P ${q(cwd)} && claude --cloud "$(cat ${q(join(dir, 'task'))})"`, `echo "${EXIT}$?"`, 'sleep 600', ''].join('\n'))
  const name = dir.split('/').pop()
  const tmux = TMUX(name)
  const made = spawnSync(TMUX_BIN, [...tmux, 'new-session', '-d', '-s', name, '-x', '200', '-y', '50', 'bash', join(dir, 'start.sh')],
    { env, encoding: 'utf8' })
  let out = ''
  for (let i = 0; i < (made.status === 0 ? START_WAIT : 0); i++) {      // no window: nothing to wait for
    out = spawnSync(TMUX_BIN, [...tmux, 'capture-pane', '-p', '-J', '-S', '-', '-t', name], { encoding: 'utf8' }).stdout ?? ''
    if (startedOf(out, null).link || out.includes(EXIT)) break
    spawnSync(SLEEP_BIN, ['1'])
  }
  spawnSync(TMUX_BIN, [...tmux, 'kill-server'])
  rmSync(dir, { recursive: true, force: true })
  const status = Number(out.match(new RegExp(`${EXIT}(\\d+)`))?.[1] ?? Number.NaN)
  const printed = out.split('\n').filter((l) => !l.startsWith(EXIT)).join('\n')
  return { out: made.status === 0 ? printed : `tmux: ${made.stderr?.trim() || 'no window'}`, status: Number.isNaN(status) ? null : status }
}

// The CloudWorld of runner/ts/cloud.ts, and the git that takes a cloud branch in: <repo> the clone, <wt> the item's
// worktree
export function cloudWorld(f, repo, wt) {
  return {
    cloudOn: () => settingsAt(f.t, [f.lane, '--cloud']) === 'on',
    cloudNote: () => readText(join(f.t, 'runner', f.lane === 'tools' ? 'prompt-cloud.md' : 'prompt-cloud-app.md')),
    startCloud: (task) => {
      const ran = claudeCloud(task, repo, ownEnv())
      const started = startedOf(ran.out, ran.status)
      return started.link || !ran.error ? started : { link: '', why: `claude --cloud: ${ran.error.message}` }
    },
    remoteSha: (branch) => (git(repo, 'ls-remote', 'origin', `refs/heads/${branch}`).stdout ?? '').split(/\s/)[0] ?? '',
    takeCloud: (cloud, sha) => gitOk(wt, 'fetch', '-q', 'origin', cloud) && gitOk(wt, 'reset', '-q', '--hard', sha),
    dropCloud: (cloud, sha) => {                     // a push after <sha> keeps it
      quietGit(repo, 'push', '-q', `--force-with-lease=refs/heads/${cloud}:${sha}`, 'origin', `:refs/heads/${cloud}`)
    },
  }
}
