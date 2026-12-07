use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrNumber;

#[derive(Clone, Copy)]
pub(crate) struct Arg<'a>(pub(crate) &'a str);

impl<'a> Arg<'a> {
    pub(crate) fn number(self) -> Result<PrNumber, Failure> {
        let Self(text) = self;
        let refused = || usage(format!("{text:?} is not a PR number"));
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(refused());
        }
        text.parse().map_err(|_| refused())
    }

    pub(crate) fn path(self) -> Result<&'a str, Failure> {
        let Self(path) = self;
        let plain = path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./ @+".contains(c));
        if path.is_empty()
            || path.starts_with(['/', '-'])
            || path.split('/').any(|part| part == "..")
            || !plain
        {
            return Err(usage(format!("{path:?} is not a path inside the repo")));
        }
        Ok(path)
    }

    pub(crate) fn pattern(self) -> Result<&'a str, Failure> {
        let Self(text) = self;
        if text.is_empty() || text.starts_with('-') {
            return Err(usage(format!("{text:?} is not a pattern")));
        }
        Ok(text)
    }
}
