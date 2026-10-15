// The charts' tests' shared count of a picture's pixels (weekmarks.test.ts, keep.test.ts)
import type { Rgb } from '../hooks/palette.ts'

// How many pixels of a picture are `c`, at any strength (`thin`: only the softened ones, as the dashed drops draw)
export function count(src: { rgba: string }, c: Rgb, thin = false) {
  const bytes = Uint8Array.from(atob(src.rgba), (ch) => ch.charCodeAt(0))
  let n = 0
  for (let i = 0; i < bytes.length; i += 4) if (bytes[i] === c.r && bytes[i + 1] === c.g && bytes[i + 2] === c.b && bytes[i + 3]! > 0 && (!thin || bytes[i + 3]! < 255)) n += 1
  return n
}
