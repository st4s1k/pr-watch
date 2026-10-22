// run-queue.sh side-by-side <built.png> <mockup.png> --out <picture.png>: the built part next to its accepted mockup,
// in one picture (sidebyside.ts's DESCRIPTION, its --help, says it all; its pure part is there). This part reads the
// pictures, shoots the page in headless Chrome (chrome.mjs), reads the picture's words (realwords.ts) and writes it
import { mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { basename, dirname, extname, join, resolve } from 'node:path'
import { shoot } from './chrome.mjs'
import { page as neutralPage } from './neutral.ts'
import { config, pairs as pairsOf } from './neutral.mjs'
import { check, Failed, said } from './realwords.ts'
import { clipOf, edgeOf, figure, HELP, kept, NO_PAGE, parse, pngSize, REAL, sheet, Stop, Usage, usage,
  withBase } from './sidebyside.ts'
import { run as swift } from './swifttool.mjs'

const isFile = (path) => {
  try {
    return statSync(path).isFile()
  } catch {
    return false
  }
}

// A PNG as figure() and kept() take it: its file, its data in base64, its size in CSS px (at <scale>, else its dpi's)
const picture = (file, scale = null) => {
  const data = readFileSync(file)
  return { file, data: data.toString('base64'), size: pngSize(data, file, scale) }
}

// Shoots the mockup's page again into <shot>, at the mockup's size, with neutral names (neutral.ts)
async function neutralCopy(mockup, page, scale, pairs, shot) {
  const [width, height] = picture(mockup, scale).size
  const text = withBase(neutralPage(readFileSync(page, 'utf8'), pairs), dirname(resolve(page)))   // its own files
  writeFileSync(shot + '.html', text)
  await shoot(shot + '.html', shot, width, height)
}

// Stops the run while the shot picture shows a real word; <blur>: the built half's are blurred first. The halves
// meet halfway across the gap, in the picture's device px
function checked(png, builtWidth, width, pairs, blur) {
  const edge = edgeOf(picture(png, 1).size[0], builtWidth, width)
  let shown
  try {
    shown = check(swift, png, pairs, edge, blur)
  } catch (e) {
    if (!(e instanceof Failed)) throw e
    throw new Stop(`side-by-side: the picture's words could not be read, so real names cannot be ruled out: ${e.message}. ` +
      'Nothing was written.')
  }
  if (shown.length) throw new Stop(REAL.replace('{said}', () => said(shown, 'The picture')))
}

async function sideBySide(a) {
  const clip = clipOf(a.mockupClip)
  for (const file of [a.built, a.mockup]) picture(file)   // both PNGs, before anything is written
  const page = a.mockupPage || a.mockup.slice(0, a.mockup.length - extname(a.mockup).length) + '.html'
  if (!a.asDrawn && !isFile(page)) {
    throw new Stop(a.mockupPage ? `side-by-side: --mockup-page ${page}: no such file`
      : NO_PAGE.replace('{mockup}', () => a.mockup).replace('{page}', () => basename(page)))
  }
  const out = resolve(a.out)
  mkdirSync(dirname(out), { recursive: true })
  const temp = join(dirname(out), `.${basename(out)}`)
  const pairs = pairsOf(a.config)
  try {
    let right
    if (a.asDrawn) right = figure('Mockup', picture(a.mockup, a.mockupScale), { clip, pairs })
    else {
      await neutralCopy(a.mockup, page, a.mockupScale, pairs, temp + '.mockup.png')
      right = figure('Mockup', picture(temp + '.mockup.png'), { named: a.mockup, clip, note: ' · names made neutral', pairs })
    }
    const left = a.redraw ? kept(picture(a.built), a.redraw, a.builtName) : figure('Built', picture(a.built, a.builtScale), { pairs })
    const [sheetPage, width, height] = sheet(left, right)
    writeFileSync(temp + '.html', sheetPage)
    await shoot(temp + '.html', temp + '.png', width, height)
    checked(temp + '.png', left[1], width, pairs, a.blurBuilt)
    renameSync(temp + '.png', out)                   // only now: with --redraw, out is the picture read
  } finally {
    for (const made of ['.html', '.png', '.png.blur.png', '.mockup.png', '.mockup.png.html']) {
      rmSync(temp + made, { force: true })           // only the picture stays
    }
  }
  console.log(out)
}

export async function main(args) {
  try {
    const a = parse(args, config())
    if (a.help) {
      console.log(HELP)
      return 0
    }
    await sideBySide(a)
    return 0
  } catch (e) {
    if (e instanceof Usage) {
      console.error(usage(e.message))
      return 2
    }
    if (!(e instanceof Stop)) throw e
    console.error(e.message)
    return 1
  }
}
