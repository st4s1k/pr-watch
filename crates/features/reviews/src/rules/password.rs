use prw_types::failure::{refused, usage, Failure};

#[derive(Debug, PartialEq, Eq)]
pub struct EndArgs<'a> {
    pub verdict: &'a str,
    pub head: &'a str,
}

pub struct PassWordRule;

impl PassWordRule {
    pub fn check_own_pr(
        session_id: &str,
        session_pr: Option<&str>,
        key: &str,
    ) -> Result<(), Failure> {
        if session_id.is_empty() {
            return Ok(());
        }
        match session_pr {
            Some(pr) if pr == key => Ok(()),
            _ => Err(refused(format!("{key} is not your PR"))),
        }
    }

    pub fn check_own_repo(
        session_id: &str,
        session_pr_repo: Option<&str>,
        repo_name: &str,
    ) -> Result<(), Failure> {
        if session_id.is_empty() {
            return Ok(());
        }
        if session_pr_repo == Some(repo_name) {
            Ok(())
        } else {
            Err(refused(format!("{repo_name} is not your PR")))
        }
    }

    pub fn parse_end_args<'a>(
        verdict: Option<&'a str>,
        no_mark: bool,
        head: Option<&'a str>,
    ) -> Result<EndArgs<'a>, Failure> {
        let verdict = match (verdict, no_mark) {
            (Some(verdict), _) => verdict,
            (None, true) => "none",
            (None, false) => {
                return Err(usage(
                    "end-pass needs --verdict approve|request|comment|none, or --no-mark",
                ));
            }
        };
        let head = head.ok_or_else(|| usage("end-pass needs --head, the head you read"))?;
        Ok(EndArgs { verdict, head })
    }
}

#[cfg(test)]
#[path = "tests/password.rs"]
mod tests;
