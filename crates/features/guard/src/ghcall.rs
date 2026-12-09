use crate::keptoff::KeptOff;
use crate::limits::Limits;
use crate::Error;
use prw_action::action::Word;

const PAGES: [(&str, &str); 13] = [
    ("pr view", "c"),
    ("pr diff", ""),
    ("pr checks", ""),
    ("pr list", "d"),
    ("pr ls", "d"),
    ("run view", "v"),
    ("repo view", ""),
    ("release view", ""),
    ("issue view", "c"),
    ("issue list", ""),
    ("issue ls", ""),
    ("search code", ""),
    ("search prs", ""),
];

fn opens_page(line: &str, rest: &[String]) -> bool {
    let Some((_, bundled)) = PAGES.iter().find(|(read, _)| *read == line) else {
        return false;
    };
    rest.iter().any(|arg| {
        arg == "--web"
            || arg.starts_with("--web=")
            || arg == "-w"
            || (!bundled.is_empty() && *arg == format!("-{bundled}w"))
    })
}

fn is_field(arg: &str) -> bool {
    arg.starts_with("-f")
        || arg.starts_with("-F")
        || ["--field", "--raw-field"].iter().any(|flag| {
            arg.strip_prefix(flag)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
        })
}

pub(crate) struct GhCall<'a> {
    pub(crate) args: &'a [String],
    pub(crate) limits: &'a Limits,
}

impl GhCall<'_> {
    fn method(&self) -> Option<&str> {
        let mut words = self.args.iter().map(String::as_str);
        while let Some(arg) = words.next() {
            if arg == "-X" || arg == "--method" {
                return Some(words.next().unwrap_or_default());
            }
            if let Some(named) = arg
                .strip_prefix("--method=")
                .or_else(|| arg.strip_prefix("-X"))
            {
                return Some(named);
            }
        }
        None
    }

    fn api(&self) -> Result<(), Error> {
        let refuse = || {
            Err("gh api only reads for you: -X GET (or none), -f only with GET or on a search/ path; no other -X, --input or mutation".into())
        };
        let args = self.args;
        if args
            .iter()
            .any(|arg| arg == "--input" || arg.contains("mutation"))
        {
            return refuse();
        }
        let fields = args.iter().any(|arg| is_field(arg));
        match self.method() {
            Some(named) if named.eq_ignore_ascii_case("GET") => Ok(()),
            Some(_) => refuse(),
            None if fields && !args.iter().any(|arg| arg.starts_with("search/")) => refuse(),
            None => Ok(()),
        }
    }

    fn full_name_hint(&self) -> String {
        let reads_log = self
            .limits
            .spec
            .words
            .iter()
            .any(|word| word.name == Word::Read && word.forms.contains(&"log"));
        if reads_log {
            format!(
                ". A watched repo's full name, for `-R` and `gh api`, is the first line of `{} read log <repo>`",
                self.limits.kind.binary()
            )
        } else {
            String::new()
        }
    }

    pub(crate) fn check(&self) -> Result<(), Error> {
        let args = self.args;
        let line = args
            .iter()
            .take(2)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        if line.starts_with("pr merge") || line.starts_with("pr review") {
            return Err("PR Watch merges and reviews, you do not".into());
        }
        if let Some(kept) = KeptOff::line(&format!("gh {line}")) {
            return Err(Error::KeptOff(kept.into()));
        }
        let allowed = self
            .limits
            .spec
            .gh
            .iter()
            .any(|read| line == *read || (*read == "api" && line.starts_with("api")));
        if !allowed {
            return Err(Error::Refused(format!(
                "gh {line} is not one of your reads. You may run: gh {}{}",
                self.limits.spec.gh.join(", gh "),
                self.full_name_hint()
            )));
        }
        if opens_page(&line, args.get(2..).unwrap_or_default()) {
            return Err(Error::Refused(format!(
                "gh {line} --web opens a page in your browser; read it here with gh {line} (add --json for fields)"
            )));
        }
        if args.first().is_some_and(|first| first == "api") {
            return self.api();
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/ghcall.rs"]
mod tests;
