// What the chart numbers share: a path of points (x in % of the week's time, y in % of the week used), its height at
// an x, and the part of it between two x. Pure, no $.
export type At = [number, number]                      // x in % of the week's time, y in % of the week used

// A path's height at `x`, from the points around it (the first or the last one outside them)
export function heightAt(path: At[], x: number) {
  const after = path.findIndex(([px]) => px >= x)
  if (after < 0) return path[path.length - 1]![1]
  if (after === 0) return path[0]![1]
  const [[x0, y0], [x1, y1]] = [path[after - 1]!, path[after]!]
  return x1 === x0 ? y1 : y0 + ((y1 - y0) * (x - x0)) / (x1 - x0)
}

// The part of a path from x `a` to x `b`: the points within them and the ends where it crosses them; [] when it has none there
export function cutAt(path: At[], a: number, b: number): At[] {
  if (!path.length || path[path.length - 1]![0] < a || path[0]![0] > b || a >= b) return []
  const [lo, hi] = [Math.max(a, path[0]![0]), Math.min(b, path[path.length - 1]![0])]
  return [[lo, heightAt(path, lo)], ...path.filter(([x]) => x > lo && x < hi), [hi, heightAt(path, hi)]]
}
