use prw_core::githost::{MockGitHost, SignInRefused};

use super::GithubToken;

fn saved(answer: Result<&str, SignInRefused>, token: &str) -> (bool, String) {
    let mut account = MockGitHost::new();
    let answer = answer.map(|login| login.parse().unwrap());
    account
        .expect_sign_in()
        .returning(move |_, _| answer.clone());
    GithubToken::save(Ok(&account), "ghe.example.com", token)
}

#[test]
fn a_good_token_says_who_and_where() {
    assert_eq!(
        saved(Ok("ann"), "tok"),
        (true, "Signed in as ann on ghe.example.com".into())
    );
}

#[test]
fn a_refused_token_says_so_in_one_line() {
    assert_eq!(
        saved(Err(SignInRefused::Refused), "tok"),
        (false, "GitHub refused this token.".into())
    );
}

#[test]
fn a_token_that_lacks_scopes_names_them() {
    let lacks = |names: &[&str]| {
        saved(
            Err(SignInRefused::Lacks(
                names.iter().map(ToString::to_string).collect(),
            )),
            "tok",
        )
        .1
    };
    assert_eq!(lacks(&["workflow"]), "This token lacks the workflow scope.");
    assert_eq!(
        lacks(&["repo", "workflow"]),
        "This token lacks the repo and workflow scope."
    );
    assert_eq!(
        lacks(&["repo", "read:org", "workflow"]),
        "This token lacks the repo, read:org and workflow scope."
    );
}

#[test]
fn a_host_that_does_not_answer_saves_nothing() {
    assert_eq!(
        saved(Err(SignInRefused::Unreached("down".into())), "tok"),
        (
            false,
            "Can't reach ghe.example.com: the token is not saved.".into()
        )
    );
}

#[test]
fn an_empty_field_asks_for_a_token_without_a_call() {
    let account = MockGitHost::new();

    assert_eq!(
        GithubToken::save(Ok(&account), "ghe.example.com", "  "),
        (false, "Paste a token first.".into())
    );
}

#[test]
fn a_token_that_could_not_be_saved_says_why_not_unreachable() {
    assert_eq!(
        saved(
            Err(SignInRefused::Unsaved("Keychain said no".into())),
            "tok"
        ),
        (false, "The token is not saved: Keychain said no.".into())
    );
}
