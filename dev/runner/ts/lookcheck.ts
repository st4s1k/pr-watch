// A side-by-side picture in a build: tests/looks/*.png, kept where it is. A look build shoots nothing and ship-docs no
// longer asks for one (the maintainer, 2026-10-23: "yes" to dropping the look builds' shot step; he checks the look in
// the app). The names check (namecheck.ts) still reads the pictures a build does change. Pure: the build's pictures come
// from builddiff.mjs (shipdocsworld.mjs).

export const LOOKS = 'tests/looks/'                  // not shipped in the app, not a docs picture

// A changed file that may be a side-by-side picture: tests/looks/*.png (the caller checks it is a real PNG)
export const isLook = (name: string) => name.startsWith(LOOKS) && name.endsWith('.png')
