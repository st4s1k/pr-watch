//! gh: only the reads the kind may do. A merge, a review, an edit, a comment or any change through the API is PR Watch's.
use crate::keptoff::KeptOff;
use crate::limits::Limits;
use crate::Error;
use prw_core::action::Word;

/// The reads that open a page in your browser with `--web` (`-w`), each with the one other short switch that may come
/// bundled before the `w` (`-cw`). Not `run list`: there `-w` is `--workflow`, a filter. A pass may show nothing on your
/// screen.
const PAGES: [(&str, &str); 10] = [
    ("pr view", "c"),
    ("pr diff", ""),
    ("pr checks", ""),
    ("pr list", "d"),
    ("pr ls", "d"),
    ("run view", "v"),
    ("repo view", ""),
    ("issue view", "c"),
    ("issue list", ""),
    ("issue ls", ""),
];

/// The call asks gh to open its page in your browser.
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

/// A flag that adds a field, alone or with the field attached (`-ftitle=x`, `--field=a=b`): with GET a query
/// parameter, otherwise (gh then sends POST) a write.
fn is_field(arg: &str) -> bool {
    arg.starts_with("-f")
        || arg.starts_with("-F")
        || ["--field", "--raw-field"].iter().any(|flag| {
            arg.strip_prefix(flag)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
        })
}

/// A `gh` call: the words after `gh`, and the limits of its kind.
pub(crate) struct GhCall<'a> {
    pub(crate) args: &'a [String],
    pub(crate) limits: &'a Limits,
}

impl GhCall<'_> {
    /// The method a `gh api` call names: `-X GET`, `-XGET`, `--method GET` or `--method=GET`. Some("") when the flag has
    /// no word after it.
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

    /// `gh api`: a read. A GET is, with or without fields (they are query parameters); so is a search path with fields.
    /// Another method, `--input`, a field on any other path (gh sends POST) and a mutation are not.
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

    /// Where a watched repo's full name is read, said to the kinds that hold `prw read log`: a session that had to guess
    /// the name searched GitHub for it and read another repo (2026-11-11).
    fn full_name_hint(&self) -> &'static str {
        let reads_log = self
            .limits
            .spec
            .words
            .iter()
            .any(|word| word.name == Word::Read && word.forms.contains(&"log"));
        if reads_log {
            ". A watched repo's full name, for `-R` and `gh api`, is the first line of `prw read log <repo>`"
        } else {
            ""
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
            return Err(Error::KeptOff(kept));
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
