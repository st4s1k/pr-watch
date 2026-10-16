// The cloud build's world (runner/ts/cloud.ts), read and written for real: the lane's cloud setting
// (runner/settings.py <lane> --cloud), runner/prompt-cloud.md, `claude --cloud` in the clone, the cloud's branch on
// origin (git ls-remote), taken into the item's branch and deleted from origin once landed or parked.
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { startedOf } from './cloud.ts'
import { git, gitOk, gitOut, isDir, ownEnv, python, quietGit, readText } from './world.mjs'

const START_WAIT = 300                              // seconds `claude --cloud` has to say its session
const TMUX = ['-L', 'pr-watch-cloud']               // a tmux server of its own: its sessions get this env, not a user's
const EXIT = '__cloud_exit '                        // the line the window prints once claude has ended
const COPY = 'personal'                             // the github.com copy (dev/memory personal-github-copy): a cloud
                                                    // session cannot reach GitHub Enterprise, the clone's origin here

// The remote the cloud session clones and pushes to: the copy when the clone has one, else origin
const cloudRemote = (repo) => (gitOk(repo, 'remote', 'get-url', COPY) ? COPY : 'origin')

// Where `claude --cloud` starts, as it takes its repo from the folder's origin: the clone itself, or a clone of the copy
// beside the worktrees (pr-watch-work/cloud), brought to the copy's main each time; '' when git could not make it
function startFolder(repo) {
  if (cloudRemote(repo) === 'origin') return repo
  const folder = join(dirname(repo), 'pr-watch-work', 'cloud')
  mkdirSync(dirname(folder), { recursive: true })
  if (!isDir(folder) && !gitOk(dirname(folder), 'clone', '-q', '--depth', '1', gitOut(repo, 'remote', 'get-url', COPY),
    folder)) return ''
  return gitOk(folder, 'fetch', '-q', '--depth', '1', 'origin', 'main') &&
    gitOk(folder, 'reset', '-q', '--hard', 'FETCH_HEAD') ? folder : ''
}

// `claude --cloud <task>` in <cwd>, with <env> exactly: a terminal it needs (it refuses to start without one: "--cloud
// requires an interactive terminal"), so it runs in a throwaway tmux window, read until it shows its link or ends, then
// closed (it stays open after the link). No tmux (a Linux VM): run plainly. What it printed, and its exit status.
function claudeCloud(task, cwd, env) {
  if (spawnSync('tmux', ['-V']).status !== 0) {
    const ran = spawnSync('claude', ['--cloud', task], { cwd, encoding: 'utf8', env, timeout: START_WAIT * 1000,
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
  spawnSync('tmux', [...TMUX, 'new-session', '-d', '-s', name, '-x', '200', '-y', '50', 'bash', join(dir, 'start.sh')],
    { env })
  let out = ''
  for (let i = 0; i < START_WAIT; i++) {
    out = spawnSync('tmux', [...TMUX, 'capture-pane', '-p', '-J', '-S', '-', '-t', name], { encoding: 'utf8' }).stdout ?? ''
    if (startedOf(out, null).link || out.includes(EXIT)) break
    spawnSync('sleep', ['1'])
  }
  spawnSync('tmux', [...TMUX, 'kill-session', '-t', name])
  rmSync(dir, { recursive: true, force: true })
  const status = Number(out.match(new RegExp(`${EXIT}(\\d+)`))?.[1] ?? NaN)
  return { out: out.split('\n').filter((l) => !l.startsWith(EXIT)).join('\n'), status: Number.isNaN(status) ? null : status }
}

// The CloudWorld of runner/ts/cloud.ts, and the git that takes a cloud branch in: <repo> the clone, <wt> the item's
// worktree
export function cloudWorld(f, repo, wt) {
  return {
    cloudOn: () => python(join(f.t, 'runner', 'settings.py'), f.lane, '--cloud').out.trim() === 'on',
    cloudNote: () => readText(join(f.t, 'runner', 'prompt-cloud.md')),
    startCloud: (task) => {
      const cwd = startFolder(repo)
      if (!cwd) return { link: '', why: `no clone of ${COPY} to start the cloud session from` }
      const ran = claudeCloud(task, cwd, ownEnv())
      const started = startedOf(ran.out, ran.status)
      return started.link || !ran.error ? started : { link: '', why: `claude --cloud: ${ran.error.message}` }
    },
    remoteSha: (branch) => (git(repo, 'ls-remote', cloudRemote(repo), `refs/heads/${branch}`).stdout ?? '').split(/\s/)[0] ?? '',
    takeCloud: (cloud, sha) => gitOk(wt, 'fetch', '-q', cloudRemote(repo), cloud) && gitOk(wt, 'reset', '-q', '--hard', sha),
    dropCloud: (cloud, sha) => {                     // a push after <sha> keeps it
      quietGit(repo, 'push', '-q', `--force-with-lease=refs/heads/${cloud}:${sha}`, cloudRemote(repo), `:refs/heads/${cloud}`)
    },
  }
}
