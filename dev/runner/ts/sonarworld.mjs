// The SonarWorld of runner/ts/sonar.ts, read and written for real: origin/main's commit, state/sonar-seen.json, the scan
// (sonar-rescan.sh --quiet) and the issues, asked of the server through the sonar CLI (~/.local/share/sonarqube-cli/bin/
// sonar, logged in), the Tests heading's line in tests-job.json. A server that cannot be asked
// throws: the look says so in queue.log and queues nothing.
import { spawnSync } from 'node:child_process'
import { renameSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { issuesOf } from './sonar.ts'
import { firstLine, gitOut, readJson, sonarState } from './world.mjs'

export const SONAR = join(homedir(), '.local/share/sonarqube-cli/bin/sonar')
export const PAGE = 500                              // the issues API's largest page
export const MOST_PAGES = 20                         // 10 000 issues: the API's limit
const SCAN_MINUTES = 30                              // a scan that takes longer is stuck (Docker hung): scan failed

export const totalOf = (text) => {                   // the "total" of a page of the API
  const total = JSON.parse(text.slice(text.indexOf('{'))).total
  if (typeof total !== 'number') throw new Error('sonar api: no total in its answer')
  return total
}

// The API's answer for <project>, a page of JSON (after the CLI's banner)
export const askIssues = (project, query) => {
  const ran = spawnSync(SONAR, ['api', 'get', `/api/issues/search?componentKeys=${project}&${query}`], { encoding: 'utf8' })
  if (ran.status !== 0) throw new Error(firstLine(ran.stderr ?? '') || firstLine(ran.stdout ?? '') || 'sonar api failed')
  return ran.stdout ?? ''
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
      const ran = spawnSync(join(f.t, 'sonar-rescan.sh'), ['--quiet'], { encoding: 'utf8', timeout: SCAN_MINUTES * 60000 })
      const said = firstLine(ran.stdout ?? '') || firstLine(ran.stderr ?? '') || String(ran.error ?? '') || 'no word'
      if (ran.status === 0) return {}
      return ran.status === 3 ? { skipped: said } : { failed: said }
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
    sonarLine: (text) => sonarState(join(f.s, 'tests-job.json'), text),
  }
}
