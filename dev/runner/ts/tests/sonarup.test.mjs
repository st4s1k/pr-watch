// dev/sonar-up.sh with a fake docker and curl on PATH: a stopped container is started and waited for, no container,
// a failed start, Docker down and a server that never comes up each say their own line and exit 3.
// Run alone: node --no-warnings --test runner/ts/tests/sonarup.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'

const SCRIPT = join(dirname(fileURLToPath(import.meta.url)), '../../../sonar-up.sh')

// docker: { info, inspect: 'true' | 'false' | 'none', start }; the server answers UP once the container is started (or from the start)
function run({ info = true, inspect = 'false', start = true, upAtStart = false, upAfterStart = true } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'sonarup-'))
  const bin = (name, body) => { writeFileSync(join(dir, name), `#!/bin/bash\n${body}\n`); chmodSync(join(dir, name), 0o755) }
  bin('docker', `case "$1" in
  info) exit ${info ? 0 : 1} ;;
  inspect) ${inspect === 'none' ? 'exit 1' : `echo ${inspect}`} ;;
  start) ${start ? `touch "${dir}/started"` : 'exit 1'} ;;
esac`)
  bin('curl', `${upAtStart ? 'echo \'{"status":"UP"}\'; exit 0' : ''}
[ -e "${dir}/started" ] && ${upAfterStart} && { echo '{"status":"UP"}'; exit 0; }
exit 22`)
  const ran = spawnSync('/bin/bash', [SCRIPT], { encoding: 'utf8', env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, SONAR_WAIT: '2', SONAR_POLL: '1' } })
  rmSync(dir, { recursive: true, force: true })
  return ran
}

test('a stopped container is started, waited for, and said once on stderr', () => {
  const ran = run()
  assert.equal(ran.status, 0)
  assert.equal(ran.stderr.trim(), 'sonar: started its stopped container')
  assert.equal(ran.stdout, '')
})

test('a server already up is left alone', () => {
  const ran = run({ upAtStart: true })
  assert.equal(ran.status, 0)
  assert.equal(ran.stderr, '')
})

test('no container, a failed start, Docker down and never up each say their line', () => {
  assert.deepEqual([run({ inspect: 'none' }).status, run({ inspect: 'none' }).stdout.trim()], [3, 'no SonarQube container'])
  assert.equal(run({ start: false }).stdout.trim(), 'SonarQube container did not start')
  assert.equal(run({ info: false }).stdout.trim(), 'Docker not running')
  const never = run({ upAfterStart: false })
  assert.equal(never.status, 3)
  assert.match(never.stdout, /^SonarQube not up after/)
})
