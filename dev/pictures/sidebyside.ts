// run-queue.sh side-by-side: the built part next to its accepted mockup, in one picture (DESCRIPTION below says it
// all; it is its --help). The pure part: the PNGs' sizes and dpi, the page that puts the two side by side, the
// arguments; side-by-side.mjs reads, shoots (chrome.mjs) and writes.
import { swap, type Pair } from './neutral.ts'

export const DESCRIPTION = `run-queue.sh side-by-side <built.png> <mockup.png> --out <picture.png>: the built part next to its accepted
mockup, in one picture, each at its real size with its name above it: "Built" on the left, "Mockup" on the right, each
with its file and its width in CSS px.

A build that changes the look puts this picture in its commit, in tests/looks/ (runner/prompt.md; ship-docs refuses
the item without one). The maintainer, 2026-10-08: "the styles don't match ... I like the mockup style it's cleaner,
more modern". A picture at 144 dpi counts as a 2x shot (mock.py, page-shots.py), one at 72 dpi or with no dpi as 1x
(shoot.py); --built-scale 2 or --mockup-scale 2 for a 2x shot with no dpi (some older mockups). Shot by headless
Chrome (chrome.mjs): no window.

The mockup is drawn again from its page with neutral names (neutral.ts): tests/looks/ is in PR Watch's tracked files,
and those keep no real names (found 2026-10-13). Its page is the .html beside the picture (mock.py writes both), or
--mockup-page. Give the whole accepted picture; --mockup-clip X,Y,W,H shows a part of it (CSS px). A picture with
no page is refused, unless --as-drawn: you read every word in it and none is a real name.
--redraw W: the first picture is an earlier side-by-side picture. Its built half stays as it is, cut as its name line
"Built · <file> · W px wide" says (--built-name <file> when it is not built.png); the mockup half is drawn again (for
the pictures made before neutral names).
The finished picture's words are read (realwords.ts: Vision, headless) and it is refused while either half shows a
real word: a team's ticket key, a word of the word lists or the config, a login or name in PR Watch's authors.json;
each is named with its half (found 2026-10-13: 11 built halves shot from real data). --blur-built blurs the built
half's instead, as neutral.ts blurs a screenshot. The picture is written only once it is shot and checked: a failed
run keeps the old one.`

const USAGE = `usage: side-by-side [-h] --out OUT [--built-scale BUILT_SCALE] [--mockup-scale MOCKUP_SCALE]
                    [--mockup-page MOCKUP_PAGE] [--mockup-clip MOCKUP_CLIP] [--as-drawn] [--redraw W]
                    [--built-name BUILT_NAME] [--blur-built] [--config CONFIG]
                    built mockup`

export const HELP = `${USAGE}

${DESCRIPTION}

positional arguments:
  built                 the shot of the part as built; with --redraw, the earlier side-by-side picture
  mockup                the accepted mockup's picture, whole

options:
  -h, --help            show this help message and exit
  --out OUT             the picture to write, e.g. ../pr-watch-work/dev/tests/looks/<item>.png
  --built-scale BUILT_SCALE
                        the built shot's scale, when its dpi does not say it
  --mockup-scale MOCKUP_SCALE
                        the mockup's scale, when its dpi does not say it
  --mockup-page MOCKUP_PAGE
                        the page the mockup was shot from, when it is not beside the picture
  --mockup-clip MOCKUP_CLIP
                        X,Y,W,H in CSS px: the part of the mockup to show
  --as-drawn            the mockup as it is: every word read, no real name
  --redraw W            keep the built half (W px wide) of the first picture
  --built-name BUILT_NAME
                        with --redraw: the file its built half's name names
  --blur-built          blur the real words the built half shows
  --config CONFIG       PR Watch's config, for its real words`

const PNG = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
export const PAD = 24                                // CSS px: around the pair
export const GAP = 32                                // between the two
const LABEL = 28                                     // each name's line
const LETTER = 8                                     // CSS px: wider than the name's average letter, so it fits on one line
const STYLE = `body { margin: 0; background: #0c0e10; color: #c9cfd1; font: 600 14px/20px -apple-system, system-ui, sans-serif; }
.pair { display: flex; gap: ${GAP}px; align-items: flex-start; padding: ${PAD}px; }
figure { margin: 0; flex: none; display: flex; flex-direction: column; gap: 8px; }
figcaption { white-space: nowrap; } img { display: block; }`
export const NO_PAGE = `side-by-side: {mockup} has no page beside it ({page}), so its names cannot be made neutral, and PR Watch
keeps no real names in its tracked files. Give the page it was shot from: --mockup-page
mockups/<folder>/<folder>.html. Or, once you have read every word in it and none is a real name (a ticket
key other than API- or ABC-, a person, the company, a repo): --as-drawn.`
export const REAL = `side-by-side: {said}
A word in the built half: shoot the part from the gallery's data, or --blur-built blurs it. A word in the mockup half:
put it in pictures/neutral-words.local.txt ("real = neutral"), so it is swapped. Nothing was written.`

// The run stopped with this said, as Python's SystemExit: side-by-side prints it and exits 1
export class Stop extends Error {}

// A wrong call: side-by-side prints the usage and this, and exits 2 (argparse's way)
export class Usage extends Error {}

export type Size = [width: number, height: number]
export type Clip = [x: number, y: number, w: number, h: number]
export type Side = [html: string, width: number, height: number]   // the height with the name line
export type Picture = { file: string; data: string; size: Size }   // its file, as given; its PNG in base64; its CSS size

// Python's round: a half goes to the even number
export function pyRound(x: number): number {
  const floor = Math.floor(x)
  const rest = x - floor
  return rest > 0.5 ? floor + 1 : rest < 0.5 ? floor : floor % 2 === 0 ? floor : floor + 1
}

const view = (data: Uint8Array) => new DataView(data.buffer, data.byteOffset, data.byteLength)
const kindAt = (data: Uint8Array, at: number) => String.fromCharCode(...data.subarray(at + 4, at + 8))

// (width, height) in CSS px: the PNG's pixels over its scale, the one given, else 2 at 144 dpi and 1 with no dpi (its
// pHYs chunk). <file>: its name in the refusal
export function pngSize(data: Uint8Array, file: string, scale: number | null = null): Size {
  if (data.length < 8 || PNG.some((b, i) => data[i] !== b)) throw new Stop(`${file}: not a PNG`)
  const bytes = view(data)
  const width = bytes.getUint32(16)
  const height = bytes.getUint32(20)
  let at = 8
  while (!scale && at + 8 <= data.length) {
    const kind = kindAt(data, at)
    if (kind === 'pHYs') {                           // unit 1: pixels per metre
      scale = data[at + 16] === 1 ? Math.max(1, pyRound(bytes.getUint32(at + 8) * 0.0254 / 72)) : 1
    }
    if (kind === 'pHYs' || kind === 'IDAT') break    // pHYs comes before the image data, or not at all
    at += 12 + bytes.getUint32(at)
  }
  return [pyRound(width / (scale || 1)), pyRound(height / (scale || 1))]
}

// The PNG with <dpi> in it (one pHYs chunk, after IHDR; an old one dropped); <crc32>: zlib's
export function withDpi(data: Uint8Array, dpi: number, crc32: (data: Uint8Array) => number): Uint8Array {
  const out: Uint8Array[] = [data.subarray(0, 8)]
  const bytes = view(data)
  let at = 8
  while (at < data.length) {
    const kind = kindAt(data, at)
    const end = at + 12 + bytes.getUint32(at)
    if (kind !== 'pHYs') out.push(data.subarray(at, end))
    if (kind === 'IHDR') {
      const perMetre = pyRound(dpi / 0.0254)
      const chunk = new Uint8Array(21)
      const c = view(chunk)
      c.setUint32(0, 9)
      chunk.set([0x70, 0x48, 0x59, 0x73], 4)         // pHYs
      c.setUint32(8, perMetre)
      c.setUint32(12, perMetre)
      chunk[16] = 1
      c.setUint32(17, crc32(chunk.subarray(4, 17)))
      out.push(chunk)
    }
    at = end
  }
  const whole = new Uint8Array(out.reduce((n, part) => n + part.length, 0))
  let n = 0
  for (const part of out) {
    whole.set(part, n)
    n += part.length
  }
  return whole
}

// Python's html.escape
const escapeHtml = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
  .replace(/"/g, '&quot;').replace(/'/g, '&#x27;')

const lastName = (path: string) => path.split('/').pop() ?? ''

// The picture at its CSS size, the PNG inside the page; only <part> (x, y, w, h) of it when given
export function shown(data: string, width: number, height: number, part: Clip | null): string {
  const picture = `<img src="data:image/png;base64,${data}" style="width:${width}px;height:${height}px`
  if (!part) return picture + '">'
  const [x, y, w, h] = part
  return `<div style="width:${w}px;height:${h}px;overflow:hidden">${picture};margin:-${y}px 0 0 -${x}px"></div>`
}

// A side's width: its picture's, or its name line's when that is wider
export const sideWidth = (name: string, width: number) => Math.max(width, [...name].length * LETTER)

// One side: its name line (the file named, the picture's by default, with neutral names), then the picture or its
// clip; as wide as the wider
export function figure(title: string, picture: Picture, opts: { named?: string; clip?: Clip | null; note?: string;
  pairs?: Pair[] } = {}): Side {
  const [width, height] = picture.size
  const [x, y, w, h] = opts.clip ?? [0, 0, width, height]
  if (Math.min(x, y) < 0 || Math.min(w, h) <= 0 || x + w > width || y + h > height) {
    throw new Stop(`--mockup-clip ${x},${y},${w},${h} is not inside the mockup (${width} x ${height} px)`)
  }
  const name = `${title} · ${swap(lastName(opts.named || picture.file), opts.pairs ?? [])} · ${w} px wide${opts.note ?? ''}`
  const wide = sideWidth(name, w)
  return [`<figure style="width:${wide}px"><figcaption>${escapeHtml(name)}</figcaption>` +
    `${shown(picture.data, width, height, opts.clip ?? null)}</figure>`, wide, LABEL + h]
}

// The built half of an earlier side-by-side picture as it is: its name line and its shot, as wide as figure() drew
// them
export function kept(picture: Picture, width: number, builtName: string): Side {
  const [full, high] = picture.size
  const wide = sideWidth(`Built · ${builtName} · ${width} px wide`, width)
  if (width <= 0 || PAD + wide > full) throw new Stop(`--redraw ${width}: ${lastName(picture.file)} is ${full} px wide`)
  return [`<figure style="width:${wide}px">${shown(picture.data, full, high, [PAD, PAD, wide, high - 2 * PAD])}</figure>`,
    wide, high - 2 * PAD]
}

// The page and its size in CSS px: [html, width, height]
export const sheet = (left: Side, right: Side): Side => [
  `<!doctype html><html><head><meta charset="utf-8"><title>side by side</title><style>${STYLE}</style>` +
  `</head><body><div class="pair">${left[0]}${right[0]}</div></body></html>`,
  PAD * 2 + GAP + left[1] + right[1], PAD * 2 + Math.max(left[2], right[2])]

// Python's urllib.parse.quote: / kept
const quote = (path: string) => encodeURIComponent(path).replace(/%2F/g, '/')
  .replace(/[!'()*]/g, (c) => '%' + c.charCodeAt(0).toString(16).toUpperCase())

// The mockup's page made neutral, with a <base> to its own folder (<folder>: absolute), so its files load
export function withBase(text: string, folder: string): string {
  const base = `<base href="file://${quote(folder)}/">`
  let found = false
  const made = text.replace(/<head\b[^>]*>/i, (head) => {
    found = true
    return head + base
  })
  return found ? made : base + text
}

// Where the halves meet, in the picture's device px: halfway across the gap
export const edgeOf = (deviceWidth: number, builtWidth: number, width: number) =>
  (PAD + builtWidth + GAP / 2) * deviceWidth / width

export function clipOf(text: string | undefined): Clip | null {
  if (!text) return null
  const parts = text.split(',')
  if (parts.length !== 4 || !parts.every((p) => /^\d+$/.test(p.trim()))) {
    throw new Stop(`--mockup-clip ${text}: give X,Y,W,H in CSS px, e.g. 0,60,750,1400`)
  }
  return parts.map((p) => Number(p.trim())) as Clip
}

export type Options = { built: string; mockup: string; out: string; builtScale: number | null; mockupScale: number | null;
  mockupPage: string; mockupClip: string; asDrawn: boolean; redraw: number | null; builtName: string; blurBuilt: boolean;
  config: string; help: boolean }

const VALUES: Record<string, keyof Options> = { '--out': 'out', '--built-scale': 'builtScale', '--mockup-scale': 'mockupScale',
  '--mockup-page': 'mockupPage', '--mockup-clip': 'mockupClip', '--redraw': 'redraw', '--built-name': 'builtName',
  '--config': 'config' }
const NUMBERS = new Set(['--built-scale', '--mockup-scale', '--redraw'])
const FLAGS: Record<string, 'asDrawn' | 'blurBuilt' | 'help'> = { '--as-drawn': 'asDrawn', '--blur-built': 'blurBuilt',
  '-h': 'help', '--help': 'help' }

// The arguments as argparse read them; Usage when they do not fit (<config>: the config's default)
export function parse(args: string[], config: string): Options {
  const o: Options = { built: '', mockup: '', out: '', builtScale: null, mockupScale: null, mockupPage: '', mockupClip: '',
    asDrawn: false, redraw: null, builtName: 'built.png', blurBuilt: false, config, help: false }
  const set = o as Record<keyof Options, unknown>
  const given: string[] = []
  let out = false
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]!
    const cut = arg.startsWith('--') ? arg.indexOf('=') : -1   // --out=<file> as --out <file>
    const flag = cut < 0 ? arg : arg.slice(0, cut)
    const inline = cut < 0 ? undefined : arg.slice(cut + 1)
    const toggle = FLAGS[flag]
    const valued = VALUES[flag]
    if (toggle && inline === undefined) o[toggle] = true
    else if (valued) {
      const value = inline ?? args[++i]
      if (value === undefined) throw new Usage(`argument ${flag}: expected one argument`)
      if (!NUMBERS.has(flag)) set[valued] = value
      else if (/^\s*[-+]?\d+\s*$/.test(value)) set[valued] = Number(value)
      else throw new Usage(`argument ${flag}: invalid int value: '${value}'`)
      if (flag === '--out') out = true
    } else if (arg.startsWith('-') && arg !== '-') {
      throw new Usage(`unrecognized arguments: ${arg}`)
    } else given.push(arg)
  }
  if (o.help) return o
  const missing = [...['built', 'mockup'].slice(given.length), ...(out ? [] : ['--out'])]
  if (missing.length) throw new Usage(`the following arguments are required: ${missing.join(', ')}`)
  if (given.length > 2) throw new Usage(`unrecognized arguments: ${given.slice(2).join(' ')}`)
  ;[o.built, o.mockup] = [given[0]!, given[1]!]
  return o
}

export const usage = (error: string) => `${USAGE}\nside-by-side: error: ${error}`
