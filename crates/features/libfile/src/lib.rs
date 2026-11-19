//! `prw libfile <path> [<entry>]`: a file of a library the repo pins, read from a package cache. What the version a
//! repo pins really ships, which the reference repos (read at their latest main) cannot say. It only reads, and only
//! inside the caches in caches.rs: a review's allowed list stays tight, so no unzip is on it.
//!
//! ```text
//!     libfile <jar>              the jar's entries, one per line
//!     libfile <folder>           the folder's files, relative, sorted
//!     libfile <file>             that file's text
//!     libfile <jar|folder> <folder>/   what is under that folder
//!     libfile <jar|folder> <entry>     that entry's text
//!
//!     libfile <cache|folder|jar> --find <name>    the folders, files and jar entries whose name holds <name>
//!     libfile <cache|folder|jar> --grep <text> [--include <glob>]   the files (jar: entries) that hold <text>
//! ```
//!
//! Exit 1: no such entry or folder, or the entry is not text; 2: no such path, a flag where the path goes, a path not
//! in a cache, or an archive that cannot be read.
mod archive;
mod caches;
mod failure;
mod folder;
mod search;

pub use caches::in_a_cache;
pub use failure::{fail, lines, run, text, Failure, Reply, USAGE};
