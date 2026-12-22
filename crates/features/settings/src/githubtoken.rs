use prw_answers::accounts::PASTE_TOKEN_FIRST;
use prw_core::githost::{GitHost, SignInRefused};

pub struct GithubToken;

impl GithubToken {
    pub fn save(account: Result<&dyn GitHost, &str>, host: &str, token: &str) -> (bool, String) {
        let token = token.trim();
        if token.is_empty() {
            return (false, PASTE_TOKEN_FIRST.into());
        }
        let account = match account {
            Ok(account) => account,
            Err(why) => return (false, format!("GitHub is not available: {why}")),
        };
        match account.sign_in(host, token) {
            Ok(login) => (true, format!("Signed in as {login} on {host}")),
            Err(SignInRefused::Refused) => (false, "GitHub refused this token.".into()),
            Err(SignInRefused::Lacks(missing)) => (
                false,
                format!("This token lacks the {} scope.", Self::named(&missing)),
            ),
            Err(SignInRefused::Unreached(_)) => (
                false,
                format!("Can't reach {host}: the token is not saved."),
            ),
            Err(SignInRefused::Unsaved(why)) => (
                false,
                format!("The token is not saved: {}.", why.trim_end_matches('.')),
            ),
        }
    }

    fn named(scopes: &[String]) -> String {
        match scopes.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            Some((last, _)) => last.clone(),
            None => String::new(),
        }
    }
}

#[cfg(test)]
#[path = "tests/githubtoken.rs"]
mod tests;
