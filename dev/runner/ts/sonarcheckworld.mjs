// The CheckWorld of runner/ts/sonarcheck.ts, for real: the build's folder <dir> through git, Docker and the server asked
// (docker info, the status page), the throwaway project made and deleted through the sonar CLI, the scan by
// run-queue.sh sonar-rescan --project <key> --dir <dir> --only <files> under a time limit, the issues through the issues API.
import { spawnSync } from 'node:child_process'
import { join, resolve } from 'node:path'
import { issuesOf, scanError } from './sonar.ts'
import { askIssues, MOST_PAGES, PAGE, SONAR, totalOf } from './sonarworld.mjs'
import { firstLine } from './world.mjs'

const SCAN_MINUTES = 3                               // a scan that takes longer is skipped
const OPEN = `issueStatuses=OPEN,CONFIRMED&ps=${PAGE}`

const ASK_SECONDS = 30                               // a hung Docker or server is "skipped", never a wait without end
const UP_SECONDS = 200                               // sonar-up waits 3 min for a started container
const lines = (text) => (text ?? '').split('\n').filter(Boolean)

const git = (dir, ...args) => {                      // a folder that is no repo throws: "skipped", not a false "clean"
  const ran = spawnSync('git', ['-C', dir, ...args], { encoding: 'utf8' })
  if (ran.status !== 0) throw new Error(lines(ran.stderr)[0] ?? 'git failed')
  return lines(ran.stdout)
}

// Every open issue of <project> (the API's pages of 500, 20 at most)
function allIssues(project) {
  const pages = []
  for (let p = 1; p <= MOST_PAGES; p++) {
    const text = askIssues(project, `${OPEN}&p=${p}`)
    pages.push(text)
    if (p * PAGE >= totalOf(text)) break
  }
  return issuesOf(pages)
}

export function sonarCheckWorld(f, folder) {
  const dir = git(resolve(folder), 'rev-parse', '--show-toplevel')[0]   // the repo's root, whatever folder was named
  const project = (path, key) => {                   // /api/projects/create or delete
    const ran = spawnSync(SONAR, ['api', 'post', path, '--data', JSON.stringify({ project: key, name: key })], { encoding: 'utf8', timeout: ASK_SECONDS * 1000 })
    if (ran.status !== 0) throw new Error(firstLine(ran.stderr ?? '') || firstLine(ran.stdout ?? '') || 'sonar api failed')
  }
  return {
    // what the build changed, before its commit: against HEAD, the build's own start (main moves under it)
    changed: () => [...git(dir, 'diff', '--name-only', '--diff-filter=d', 'HEAD'), ...git(dir, 'ls-files', '--others', '--exclude-standard')],
    branch: () => git(dir, 'branch', '--show-current')[0] ?? 'detached',
    dockerUp: () => spawnSync('docker', ['info'], { stdio: 'ignore', timeout: ASK_SECONDS * 1000 }).status === 0,
    serverUp: () => spawnSync(join(f.t, 'run-queue.sh'), ['sonar-up'], { stdio: 'ignore', timeout: UP_SECONDS * 1000 }).status === 0,   // starts a stopped container
    create: (key) => project('/api/projects/create', key),
    drop: (key) => project('/api/projects/delete', key),
    scan: (key, files) => {
      const ran = spawnSync(join(f.t, 'run-queue.sh'), ['sonar-rescan', '--quiet', '--project', key, '--dir', dir, '--only', files.join(',')],
        { encoding: 'utf8', timeout: SCAN_MINUTES * 60000 })
      if (ran.error?.code === 'ETIMEDOUT' || ran.signal) return { timedOut: true }
      if (ran.status === 0) return {}
      return { failed: scanError(ran.stdout ?? '') || scanError(ran.stderr ?? '') || String(ran.error ?? '') || 'no word' }   // the scan's first ERROR line
    },
    issues: allIssues,
    mainIssues: () => allIssues('pr-watch'),
    say: (line) => console.log(line),
  }
}
