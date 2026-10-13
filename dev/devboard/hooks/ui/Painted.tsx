// Something painted: a Raster in the terminal, painted at the drawing's frame and noted when it moves (motion.ts
// repaints it with $.ui.blit), in block bars where the terminal draws them (terminal.ts); text in the theme's colours
// where a surface has no Raster
import { drawCells, drawText, encode, moves, type Draw } from '../paint.ts'
import { drawing } from './context.ts'
import { Words } from './Words.tsx'

export function Painted({ key, draw, columns }: { key: string; draw: Draw; columns: number }) {
  const { el, terminal, palette, frame, moving, pictures } = drawing()
  if (terminal) {
    if (moves(draw)) moving.push({ key, draw, columns })
    return <el.Raster key={key} columns={columns} rows={1} cells={encode(drawCells(draw, columns, palette, frame, pictures))} />
  }
  const words = drawText(draw, columns)
  if (draw.kind === 'spin' || draw.kind === 'dot') return <Words seg={words[0] || { t: '' }} />
  return <el.Box key={key} flexDirection="row">{words.map((seg) => <Words seg={seg} />)}</el.Box>
}
