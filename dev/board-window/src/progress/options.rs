use std::path::PathBuf;

pub const USAGE: &str = "usage: prw-dev run progress [--since ISO|--all] [--peek] [--json] [--tests-job PATH] [--log PATH] [--gate PATH]";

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
