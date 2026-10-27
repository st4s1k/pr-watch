// The colours the board paints with. A Raster takes RGB, so they come from Claude Code's own theme tables (2.1.289:
// dark and light, read from its binary), picked by the session's theme. Pure, no $.

export type Rgb = { r: number; g: number; b: number }
export type Palette = Record<'success' | 'successLo' | 'blue' | 'blueLo' | 'shine' | 'warning' | 'warningLo' | 'error' | 'track' | 'tick' | 'builds' | 'prwatch' | 'sessions' | 'surface' | 'vip', Rgb>
// A cell: its character and colour (null: the terminal's own), and for a bar what it is (body, dash, mark, gap)
export type Cell = [string, Rgb | null, string?]

const rgb = (r: number, g: number, b: number): Rgb => ({ r, g, b })
export const PALETTES: Record<'dark' | 'light', Palette> = {
  dark: {                                              // theme "dark": success, claudeBlue, permissionShimmer, …
    success: rgb(78, 186, 101), successLo: rgb(44, 120, 64), blue: rgb(147, 165, 255), blueLo: rgb(87, 105, 247),
    shine: rgb(207, 215, 255), warning: rgb(255, 193, 7), warningLo: rgb(166, 128, 22), error: rgb(255, 107, 128), track: rgb(80, 80, 80),
    tick: rgb(255, 255, 255),
    builds: rgb(57, 135, 229), prwatch: rgb(25, 158, 112), sessions: rgb(217, 89, 38), surface: rgb(38, 38, 38),   // who used what (the Day view's bands)
    vip: rgb(150, 100, 255),                           // the [VIP] tag: the same violet in both themes (the maintainer, 2026-10-27)
  },
  light: {                                             // theme "light"
    success: rgb(44, 122, 57), successLo: rgb(78, 166, 92), blue: rgb(87, 105, 247), blueLo: rgb(137, 155, 255),
    shine: rgb(51, 72, 220), warning: rgb(150, 108, 30), warningLo: rgb(190, 160, 105), error: rgb(171, 43, 63), track: rgb(175, 175, 175),
    tick: rgb(0, 0, 0),
    builds: rgb(42, 120, 214), prwatch: rgb(27, 175, 122), sessions: rgb(235, 104, 52), surface: rgb(252, 252, 251),
    vip: rgb(150, 100, 255),
  },
}

// The palette for a /config theme value: any light theme gets the light one; dark, auto and the rest the dark one
export const paletteFor = (theme: unknown) => (/light/.test(String(theme || '')) ? PALETTES.light : PALETTES.dark)

export const hex = (c: Rgb): `#${string}` => `#${[c.r, c.g, c.b].map((x) => Math.round(x).toString(16).padStart(2, '0')).join('')}`   // as Ink takes it
export const mix = (a: Rgb, b: Rgb, f: number) => rgb(
  Math.round(a.r + (b.r - a.r) * f), Math.round(a.g + (b.g - a.g) * f), Math.round(a.b + (b.b - a.b) * f))
