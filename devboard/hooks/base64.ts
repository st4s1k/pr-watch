// Bytes as base64, as a Raster's cells and an Image's pixels are given: a part at a time, a picture being too big
// for one call. Pure, no $.
export function base64(bytes: Uint8Array) {
  let text = ''
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return btoa(text)
}
