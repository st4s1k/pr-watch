// The flags of `prw-dev progress` (mod.rs).
use std::path::PathBuf;

/// What a typo is told
pub const USAGE: &str = "usage: prw-dev run progress [--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]";

/// The flags
#[derive(Default, Debug, PartialEq)]
pub struct Options {
    pub peek: bool,
    pub json: bool,
    pub all: bool,
    pub since: Option<String>,
    pub tests_job: Option<PathBuf>,
    pub log: Option<PathBuf>,
    pub gate: Option<PathBuf>,
}

impl Options {
    /// The flags, or none when one is not known (a word that is no flag's value, a flag with no value)
    pub fn parse(args: &[String]) -> Option<Options> {
        let mut o = Options::default();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--peek" => o.peek = true,
                "--json" => o.json = true,
                "--all" => o.all = true,
                "--since" => o.since = Some(it.next()?.clone()),
                "--tests-job" => o.tests_job = Some(it.next()?.into()),
                "--log" => o.log = Some(it.next()?.into()),
                "--gate" => o.gate = Some(it.next()?.into()),
                _ => return None,
            }
        }
        Some(o)
    }
}
