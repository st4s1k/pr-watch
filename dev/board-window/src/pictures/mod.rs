// The pictures the dev tools make and read: a PNG's size and dpi, headless Chrome's shot, the neutral names, the picture's
// real words (Vision, through Swift) and the Swift tools' build. run-queue.sh side-by-side uses them (cmds/sidebyside.rs);
// ship-docs will use the same ones.
pub mod chrome;
pub mod neutral;
pub mod pngdpi;
pub mod realwords;
pub mod swifttool;
