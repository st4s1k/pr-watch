// The inside of a list card (Next up, Bugs, Released), a Client region register.js draws, so the card hears a click:
// a click anywhere in it selects the card (the wheel and the arrow keys then scroll it, register.js); ▲ ▼ move it a
// page; while it has the keyboard, up and down move it a row, PageUp and PageDown a page. Each posts to register.js:
// { select: true } or { move: rows }. It draws the lines words.js laid out (plain data, as the pane draws them), and
// the item a runner builds now in blue with a light that moves along it (the hooks module's Raster cannot be drawn
// here), unless `still` (reduced motion). Draws only: no $ here.
export const PAGE = { pageup: -1, pagedown: 1 }

const hex = (c) => '#' + [c.r, c.g, c.b].map((x) => Math.round(x).toString(16).padStart(2, '0')).join('')
const mix = (a, b, f) => ({ r: a.r + (b.r - a.r) * f, g: a.g + (b.g - a.g) * f, b: a.b + (b.b - a.b) * f })

// The colour of each letter of a lit title at a frame: the light a soft bump that moves a letter a frame, then pauses
export function lit(text, blue, shine, frame) {
  const chars = [...text]
  const at = frame ? (frame % (chars.length + 24)) - 4 : -99
  return chars.map((ch, i) => [ch, hex(mix(blue, shine, Math.max(0, 1 - Math.abs(i - at) / 4) * 0.85))])
}

export default function ListBox(props, surface) {
  const { Box, Text, Button } = surface.elements
  const p = props || {}
  if (surface.state === undefined) {
    surface.setState({ frame: 0, shining: { now: false } })
    if (!p.still) {
      surface.every(125, () => {
        const s = surface.state
        if (s && s.shining.now) surface.setState({ ...s, frame: s.frame + 1 })
      })
    }
    surface.onPointer((e) => {
      if (e.type === 'down') surface.post({ select: true })
    })
    surface.onKey((k) => {
      if (k.key === 'up' || k.key === 'down') surface.post({ move: k.key === 'up' ? -1 : 1 })
      else if (PAGE[k.key]) surface.post({ move: PAGE[k.key] * (p.rows || 4) })
    })
  }
  const state = surface.state || { frame: 0, shining: { now: false } }
  const lines = p.lines || []
  state.shining.now = !p.still && lines.some((l) => (l.segs || []).some((s) => s.draw && s.draw.kind === 'shimmer'))
  const seg = (s, i) => {
    if (s.draw && s.draw.kind === 'shimmer') {
      return Box({ key: 'p' + i, flexDirection: 'row', children: lit(s.draw.text, p.blue, p.shine, p.still ? 0 : state.frame)
        .map(([ch, color], j) => Text({ key: 'c' + j, color, children: [ch] })) })
    }
    return Text({ key: 'p' + i, wrap: 'truncate-end', ...(s.c ? { color: s.c } : {}), ...(s.bg ? { backgroundColor: s.bg } : {}),
      ...(s.b ? { bold: true } : {}), ...(s.d ? { dimColor: true } : {}), children: [s.t || ''] })
  }
  return Box({
    flexDirection: 'column',
    children: lines.map((l) => {
      const buttons = (l.buttons || []).map((b) => Button({ key: b.key, label: b.label,
        onPress: () => surface.post({ move: (b.label === '▲' ? -1 : 1) * (p.rows || 4) }) }))
      return Box({ key: l.key, flexDirection: 'row', columnGap: buttons.length ? 1 : 0,
        children: [Box({ key: 't', flexDirection: 'row', flexGrow: 1, flexShrink: 1, children: (l.segs || []).map(seg) }), ...buttons] })
    }),
  })
}
