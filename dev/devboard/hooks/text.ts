// The two text tools the readers and the runner share. Pure, no $.

// `s` cut to `n` characters, the cut shown by …
export function cut(s: string, n: number) {
  if (n <= 0) return ''
  const chars = [...s]
  return chars.length <= n ? s : chars.slice(0, n - 1).join('') + '…'
}

export const shortTest = (test: string) => test.split('.').pop() || test
