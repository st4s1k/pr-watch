// The pictures the dev tools make and read: a PNG's size and dpi, headless Chrome's shot, the neutral names, the picture's
// real words (Vision, through Swift) and the Swift tools' build. prw-dev run side-by-side uses them (cmds/sidebyside.rs),
// and ship-docs the same ones (cmds/shipdocs/).
pub mod chrome;
pub mod neutral;
pub mod pngdpi;
pub mod realwords;
pub mod swifttool;
pub mod word;
