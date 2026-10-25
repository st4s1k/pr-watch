// The build's SonarQube check (runner/ts/sonarcheck.ts) on a made-up world: a new issue in a changed file prints its line
// and "Sonar: 1 new", a clean scan says clean, Docker down, the time limit, a scan error and a throwing server say
// skipped, a docs-only diff says clean (no code) without asking Docker, and the throwaway project is deleted every time.
// Run alone: node --no-warnings --test runner/ts/tests/sonarcheck.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { projectKey, sonarCheck } from '../sonarcheck.ts'

const issue = (rule, file, hash = 'h1', line = 7) => ({ key: rule + file, rule, file, line, message: 'bad', quality: '', hash })

function world({ changed = ['dev/a.ts', 'README.md'], docker = true, server = true, scan = {}, found = [], main = [], boom = false } = {}) {
  const w = {
    lines: [], projects: new Set(), scans: 0, asked: [],
    changed: () => changed,
    branch: () => 'tools/a b',
    dockerUp: () => (w.asked.push('docker'), docker),
    serverUp: () => server,
    create: (k) => w.projects.add(k),
    drop: (k) => w.projects.delete(k),
    scan: (k, files) => (w.scans++, w.files = files, scan),
    issues: () => { if (boom) throw new Error('server said no\nmore'); return found },
    mainIssues: () => main,
    say: (l) => w.lines.push(l),
  }
  return w
}

test('one new issue prints its line and Sonar: 1 new', () => {
  const w = world({ found: [issue('r1', 'dev/a.ts'), issue('r2', 'dev/b.ts'), issue('r3', 'dev/a.ts', 'h9')], main: [issue('r3', 'dev/a.ts', 'h9', 3)] })
  assert.equal(sonarCheck(w), 'Sonar: 1 new')
  assert.deepEqual(w.lines, ['r1 dev/a.ts:7 bad', 'Sonar: 1 new'])
  assert.deepEqual(w.files, ['dev/a.ts'])
  assert.equal(w.projects.size, 0)
})

test('no new issue: Sonar: clean', () => {
  const w = world()
  assert.equal(sonarCheck(w), 'Sonar: clean')
  assert.deepEqual(w.lines, ['Sonar: clean'])
  assert.equal(w.projects.size, 0)
})

test('Docker down: skipped, Docker not running, no project, no scan', () => {
  const w = world({ docker: false })
  assert.equal(sonarCheck(w), 'Sonar: skipped, Docker not running')
  assert.equal(w.scans, 0)
  assert.equal(w.projects.size, 0)
})

test('the server down: skipped, SonarQube not running', () => {
  assert.equal(sonarCheck(world({ server: false })), 'Sonar: skipped, SonarQube not running')
})

test('the time limit: skipped, timed out, the project deleted', () => {
  const w = world({ scan: { timedOut: true } })
  assert.equal(sonarCheck(w), 'Sonar: skipped, timed out')
  assert.equal(w.projects.size, 0)
})

test('a scan error or a throwing API: skipped, the project deleted', () => {
  const failed = world({ scan: { failed: 'no token\nmore' } })
  assert.equal(sonarCheck(failed), 'Sonar: skipped, scan failed: no token')
  assert.equal(failed.projects.size, 0)
  const boom = world({ boom: true })
  assert.equal(sonarCheck(boom), 'Sonar: skipped, server said no')
  assert.equal(boom.projects.size, 0)
})

test('a docs-only diff: clean (no code), no scan, Docker not asked', () => {
  const w = world({ changed: ['README.md', 'specs/x.md'] })
  assert.equal(sonarCheck(w), 'Sonar: clean (no code)')
  assert.equal(w.scans, 0)
  assert.deepEqual(w.asked, [])
})

test('the project key of a branch', () => {
  assert.equal(projectKey('tools/a b'), 'pr-watch-build-tools-a-b')
})

test('the real world: what the build changed since HEAD, from any folder of the repo; no repo throws', async () => {
  const { execFileSync } = await import('node:child_process')
  const { mkdtempSync, mkdirSync, writeFileSync, rmSync } = await import('node:fs')
  const { tmpdir } = await import('node:os')
  const { join } = await import('node:path')
  const { sonarCheckWorld } = await import('../sonarcheckworld.mjs')
  const root = mkdtempSync(join(tmpdir(), 'sonarcheck-'))
  try {
    const git = (...a) => execFileSync('git', ['-C', root, '-c', 'user.name=t', '-c', 'user.email=t@t', ...a], { stdio: 'ignore' })
    git('init', '-q')
    mkdirSync(join(root, 'sub'))
    for (const n of ['a.ts', 'b.ts', 'sub/c.py']) writeFileSync(join(root, n), 'x\n')
    git('add', '.')
    git('commit', '-q', '-m', 'one')
    writeFileSync(join(root, 'a.ts'), 'y\n')
    writeFileSync(join(root, 'new.mjs'), 'z\n')
    rmSync(join(root, 'b.ts'))
    git('add', 'a.ts')
    assert.deepEqual(sonarCheckWorld({}, join(root, 'sub')).changed().sort(), ['a.ts', 'new.mjs'])
    assert.throws(() => sonarCheckWorld({}, tmpdir()))
  } finally { rmSync(root, { recursive: true, force: true }) }
})
