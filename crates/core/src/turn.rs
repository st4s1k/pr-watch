use std::path::Path;
use std::time::Duration;

use crate::cli::modelflags::ModelFlags;
use crate::cli::Cli;

pub struct Turn<'a> {
    pub cli: Cli,
    pub name: &'a str,
    pub prompt: &'a str,
    pub folder: &'a Path,
    pub flags: &'a ModelFlags,
    pub limit: Duration,
}
