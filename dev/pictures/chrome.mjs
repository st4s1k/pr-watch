// side-by-side's headless Chrome (chrome.py's, for node; mock.py keeps chrome.py): shoot(html, png, width, height)
// writes the page as a PNG at 2x and 144 dpi, so Preview shows it at real size. Chrome for Testing's headless shell
// ($CHROME, else ~/.cache/chrome-headless-shell/current: no updater). Its own profile, mock keychain, basic password
// store; killed as soon as the PNG is written (it does not always exit by itself). No window: nothing shows on the
// screen.
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { crc32 } from 'node:zlib'
import { Stop, withDpi } from './sidebyside.ts'

const chrome = () => process.env.CHROME || join(homedir(), '.cache', 'chrome-headless-shell', 'current')

// Writes <dpi> into the PNG (one pHYs chunk, after IHDR), so Preview shows it at real size; no sips (Mac only)
export const setDpi = (png, dpi = 144) => writeFileSync(png, withDpi(readFileSync(png), dpi, crc32))

const written = (png) => {
  try {
    return statSync(png).size > 0
  } catch {
    return false
  }
}

// Shoots file <html> at <width> x <height> CSS px into <png>; stops the run when Chrome wrote nothing
export async function shoot(html, png, width, height) {
  rmSync(png, { force: true })
  const profile = mkdtempSync(join(tmpdir(), 'mock-chrome-'))
  const child = spawn(chrome(), ['--headless=new', '--disable-gpu', '--use-mock-keychain', '--password-store=basic',
    `--user-data-dir=${profile}`, '--hide-scrollbars', '--force-device-scale-factor=2', `--window-size=${width},${height}`,
    `--screenshot=${png}`, 'file://' + html], { stdio: 'ignore' })
  let ended = false
  child.on('exit', () => { ended = true })
  child.on('error', () => { ended = true })
  for (let i = 0; i < 60 && !written(png) && !ended; i++) await sleep(500)   // shot, or Chrome stopped with nothing written
  await sleep(1000)
  child.kill('SIGKILL')
  spawnSync('pkill', ['-f', `user-data-dir=${profile}`])
  rmSync(profile, { recursive: true, force: true })
  if (!existsSync(png)) throw new Stop('no screenshot written')
  setDpi(png)
}
