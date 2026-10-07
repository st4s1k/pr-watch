// One segment of a row: a run of text, a button, a message box, or something painted (the story bar, a spinner).
// Props in, tree out; a press goes to the drawing's onPress.
import type { Tone } from '../model.ts'
import { barCells, encode, spinCells } from '../paint.ts'
import type { BtnSeg, InputSeg, PaintSeg, Seg, TextSeg } from '../rows/text.ts'
import { drawing } from './context.ts'

// The theme's colour keys for the reader's tones; they follow the user's light or dark theme
const COLOUR: Partial<Record<Tone, 'success' | 'permission' | 'warning' | 'error'>> = { green: 'success', blue: 'permission', amber: 'warning', red: 'error' }

export function Words({ key, seg }: { key: string; seg: TextSeg }) {
  const { Text } = drawing().el
  const color = seg.c ? COLOUR[seg.c] : undefined
  return (
    <Text key={key} wrap="truncate-end" {...(color ? { color } : {})} {...(seg.b ? { bold: true } : {})} {...(seg.d ? { dimColor: true } : {})}>
      {seg.t}
    </Text>
  )
}

function Pressable({ seg }: { seg: BtnSeg }) {
  const { el, onPress } = drawing()
  const b = seg.btn
  return (
    <el.Button key={b.key} label={b.label} {...(b.plain ? { plain: true as const } : {})} {...(b.dim ? { dimColor: true } : {})}
      {...(b.hotkey ? { hotkey: b.hotkey } : {})} onPress={() => onPress(b.press)} />
  )
}

// A text box: talk.ts's and start.ts's ui.input hooks take its Enter, so its own handler has nothing left to do
function Field({ seg }: { seg: InputSeg }) {
  const { el } = drawing()
  const i = seg.input
  return <el.Input key={i.key} placeholder={i.placeholder} value="" submitLabel={i.submit || 'add line'} {...(i.focus === false ? {} : { autoFocus: true as const })} onSubmit={() => {}} />
}

// A Raster in the terminal, noted when it spins (register.tsx repaints it); its text elsewhere
function Painted({ key, seg }: { key: string; seg: PaintSeg }) {
  const { el, terminal, palette, frame, spinning } = drawing()
  const p = seg.paint
  if (!terminal) return <el.Box key={key} flexDirection="row">{seg.alt.map((a, j) => <Words key={'a' + j} seg={a} />)}</el.Box>
  if (p.kind === 'spin') spinning.push({ key: p.key, tone: p.tone })
  const cells = p.kind === 'bar' ? barCells(p.parts, p.total, p.columns, palette) : spinCells(palette, frame, p.tone)
  return <el.Raster key={p.key} columns={p.columns} rows={1} cells={encode(cells)} />
}

export function Segment({ seg, at }: { seg: Seg; at: number }) {
  if ('paint' in seg) return <Painted key={'p' + at} seg={seg} />
  if ('input' in seg) return <Field seg={seg} />
  if ('btn' in seg) return <Pressable seg={seg} />
  return <Words key={'s' + at} seg={seg} />
}
