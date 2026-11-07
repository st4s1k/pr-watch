// The SonarWorld of runner/ts/sonar.ts, read and written for real: origin/main's commit, state/sonar-seen.json, the scan
// (run-queue.sh sonar-rescan --quiet) and the issues, asked of the server through the sonar CLI (~/.local/share/sonarqube-cli/bin/
// sonar, logged in), the commit messages since the last scan, an issue marked false positive on the server, the Tests
// heading's line in tests-job.json. A server that cannot be asked
// throws: the look says so in queue.log and queues nothing.
import { spawnSync } from 'node:child_process'
import { renameSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { issuesOf, scanError } from './sonar.ts'
import { firstLine, git, gitOut, readJson, sonarState } from './world.mjs'

export const SONAR = join(homedir(), '.local/share/sonarqube-cli/bin/sonar')
export const PAGE = 500                              // the issues API's largest page
export const MOST_PAGES = 20                         // 10 000 issues: the API's limit
const STARTED = 'sonar: started its stopped container'   // what run-queue.sh sonar-up says on stderr
const SCAN_MINUTES = 30                              // a scan that takes longer is stuck (Docker hung): scan failed

export const totalOf = (text) => {                   // the "total" of a page of the API
  const total = JSON.parse(text.slice(text.indexOf('{'))).total
  if (typeof total !== 'number') throw new Error('sonar api: no total in its answer')
  return total
}

const refuseIfFailed = (ran) => {                   // a CLI call that failed: its first word is the error
  if (ran.status !== 0) throw new Error(firstLine(ran.stderr ?? '') || firstLine(ran.stdout ?? '') || 'sonar api failed')
}

// The API's answer for <project>, a page of JSON (after the CLI's banner)
export const askIssues = (project, query) => {
  const ran = spawnSync(SONAR, ['api', 'get', `/api/issues/search?componentKeys=${project}&${query}`], { encoding: 'utf8' })
  refuseIfFailed(ran)
  return ran.stdout ?? ''
}

// A POST to the server through the CLI; a refusal throws
const postApi = (path, body) => {
  const ran = spawnSync(SONAR, ['api', 'post', path, '--data', JSON.stringify(body)], { encoding: 'utf8' })
  refuseIfFailed(ran)
}

export function sonarWorld(f) {
  const seenFile = join(f.s, 'sonar-seen.json')
  const open = 'issueStatuses=OPEN,CONFIRMED'
  return {
    mainCommit: () => gitOut(f.repo, 'rev-parse', 'origin/main'),
    seen: () => {
      const s = readJson(seenFile)
      return s && Array.isArray(s.keys) ? { keys: s.keys, commit: String(s.commit ?? ''), at: String(s.at ?? '') } : null
    },
    saveSeen: (s) => {                               // never half a file
      writeFileSync(seenFile + '.tmp', JSON.stringify(s, null, 1))
      renameSync(seenFile + '.tmp', seenFile)
    },
    scan: () => {
      const ran = spawnSync(join(f.t, 'run-queue.sh'), ['sonar-rescan', '--quiet'], { encoding: 'utf8', timeout: SCAN_MINUTES * 60000 })
      const said = scanError(ran.stdout ?? '') || scanError(ran.stderr ?? '') || String(ran.error ?? '') || 'no word'
      const note = (ran.stderr ?? '').includes(STARTED) ? { note: STARTED } : {}   // sonar-up started the stopped container
      if (ran.status === 0) return note
      return ran.status === 3 ? { ...note, skipped: said } : { ...note, failed: said }
    },
    issues: () => {
      const pages = []
      for (let p = 1; p <= MOST_PAGES; p++) {
        const text = askIssues('pr-watch', `impactSoftwareQualities=RELIABILITY,SECURITY&${open}&ps=${PAGE}&p=${p}`)
        pages.push(text)
        if (p * PAGE >= totalOf(text)) break
      }
      return issuesOf(pages)
    },
    maintainability: () => {
      return totalOf(askIssues('pr-watch', `impactSoftwareQualities=MAINTAINABILITY&${open}&ps=1`))
    },
    messages: (from, to) => {                        // from gone from main: none
      if (!from) return []
      const ran = git(f.repo, 'log', '--format=%B%x00', `${from}..${to}`)
      return ran.status === 0 ? (ran.stdout ?? '').split('\0').filter((m) => m.trim()) : []
    },
    markFalse: (key, why) => {                       // the comment first: a refused mark then leaves only a comment
      postApi('/api/issues/add_comment', { issue: key, text: why })
      postApi('/api/issues/do_transition', { issue: key, transition: 'falsepositive' })
    },
    sonarLine: (text) => sonarState(join(f.s, 'tests-job.json'), text),
  }
}
