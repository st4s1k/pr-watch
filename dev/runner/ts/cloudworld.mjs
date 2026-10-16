// The cloud build's world (runner/ts/cloud.ts), read and written for real: the lane's cloud setting
// (runner/settings.py <lane> --cloud), runner/prompt-cloud.md, `claude --cloud` in the clone, the cloud's branch on
// origin (git ls-remote), taken into the item's branch and deleted from origin once landed or parked.
import { spawnSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { startedOf } from './cloud.ts'
import { git, gitOk, gitOut, isDir, ownEnv, python, quietGit, readText } from './world.mjs'

const START_WAIT = 300                              // seconds `claude --cloud` has to say its session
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

// The CloudWorld of runner/ts/cloud.ts, and the git that takes a cloud branch in: <repo> the clone, <wt> the item's
// worktree
export function cloudWorld(f, repo, wt) {
  return {
    cloudOn: () => python(join(f.t, 'runner', 'settings.py'), f.lane, '--cloud').out.trim() === 'on',
    cloudNote: () => readText(join(f.t, 'runner', 'prompt-cloud.md')),
    startCloud: (task) => {
      const cwd = startFolder(repo)
      if (!cwd) return { link: '', why: `no clone of ${COPY} to start the cloud session from` }
      const ran = spawnSync('claude', ['--cloud', task], { cwd, encoding: 'utf8', env: ownEnv(),
        timeout: START_WAIT * 1000, stdio: ['ignore', 'pipe', 'pipe'] })
      const started = startedOf(`${ran.stdout ?? ''}\n${ran.stderr ?? ''}`, ran.status)   // a link, then a timeout: runs
      return started.link || !ran.error ? started : { link: '', why: `claude --cloud: ${ran.error.message}` }
    },
    remoteSha: (branch) => (git(repo, 'ls-remote', cloudRemote(repo), `refs/heads/${branch}`).stdout ?? '').split(/\s/)[0] ?? '',
    takeCloud: (cloud, sha) => gitOk(wt, 'fetch', '-q', cloudRemote(repo), cloud) && gitOk(wt, 'reset', '-q', '--hard', sha),
    dropCloud: (cloud, sha) => {                     // a push after <sha> keeps it
      quietGit(repo, 'push', '-q', `--force-with-lease=refs/heads/${cloud}:${sha}`, cloudRemote(repo), `:refs/heads/${cloud}`)
    },
  }
}
