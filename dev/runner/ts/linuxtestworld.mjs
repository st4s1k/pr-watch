// The LinuxWorld of runner/ts/linuxtest.ts, for real: docker through spawn (so a signal reaches this code while the test
// runs), the image built once from rust:1, the folder's Rust workspace mounted read-only with the build output in the container.
import { spawn, spawnSync } from 'node:child_process'
import { resolve } from 'node:path'
import { IMAGE } from './linuxtest.ts'
import { rustRoot } from './rustroot.mjs'

const ASK_SECONDS = 30
const BUILD_MINUTES = 15
const NEXTEST = '0.9.150'                       // the pinned cargo-nextest, a prebuilt binary
const DOCKERFILE = 'FROM rust:1\nRUN apt-get update && apt-get install -y --no-install-recommends git pkg-config libssl-dev curl && rm -rf /var/lib/apt/lists/*\n' +
  `RUN curl -LsSf https://get.nexte.st/${NEXTEST}/linux | tar zxf - -C /usr/local/cargo/bin\n`
const DOCKER = process.env.PRW_DOCKER ?? '/usr/local/bin/docker'   // by its path, never through PATH; a test names its stand-in
const docker = (args, options = {}) => spawnSync(DOCKER, args, { encoding: 'utf8', timeout: ASK_SECONDS * 1000, ...options })

export function linuxWorld(folder, name, say = console.log) {
  const rust = rustRoot(resolve(folder))
  return {
    dockerUp: () => docker(['info'], { stdio: 'ignore' }).status === 0,
    hasImage: () => docker(['image', 'inspect', IMAGE], { stdio: 'ignore' }).status === 0,
    buildImage: () => {
      const ran = docker(['build', '-t', IMAGE, '-'], { input: DOCKERFILE, timeout: BUILD_MINUTES * 60000 })
      if (ran.status !== 0) throw new Error(`image build failed: ${(ran.stderr ?? '').trim().split('\n').pop()}`)
    },
    remove: (n) => { docker(['rm', '-f', n], { stdio: 'ignore' }) },
    run: (n, limitMinutes) => new Promise((done) => {
      const child = spawn(DOCKER, ['run', '--rm', '--name', n, '-v', `${rust}:/src:ro`, '-e', 'CARGO_TARGET_DIR=/target',
        '-w', '/src', IMAGE, 'sh', '-c', 'cargo nextest run && cargo test --doc'], { stdio: ['ignore', 'pipe', 'pipe'] })
      let log = ''
      let timedOut = false
      const add = (chunk) => { log += chunk }
      child.stdout.on('data', add)
      child.stderr.on('data', add)
      const timer = setTimeout(() => { timedOut = true; docker(['rm', '-f', n], { stdio: 'ignore' }) }, limitMinutes * 60000)
      child.on('close', (status) => { clearTimeout(timer); done({ status: status ?? 1, timedOut, log }) })
      child.on('error', (e) => { clearTimeout(timer); done({ status: 1, timedOut, log: String(e) }) })
    }),
    say,
  }
}
