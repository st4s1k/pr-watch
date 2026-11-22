//! Settings › Jira's login: Work email and API token. Test asks Jira who the token belongs to and saves nothing; Save
//! keeps the pair where `prw jira login` keeps it (readable only by you), never in config.json. A token left empty keeps
//! the saved one, so the page never needs to show it. The page's own Save does not keep the pair: it hands a typed one
//! back to the boxes (`typed`) and says so (`WAITS`).
use axum::extract::State;
use axum::response::Response;
use axum::routing::post;
use axum::{Form as Posted, Router};
use prw_core::jira::{self, Login};
use prw_settings::jiralogin::JiraLogin as SettingsJiraLogin;
use serde_json::{json, Value};

use crate::form::Form;
use crate::look::Pages;
use crate::settings::blocking;

/// The Jira login part of Settings.
pub struct JiraLogin;

impl JiraLogin {
    pub fn routes() -> Router<Pages> {
        Router::new()
            .route("/settings/jira/test", post(Self::test))
            .route("/settings/jira/login", post(Self::save))
    }

    /// What the page's Save says of a typed pair it does not keep.
    pub(crate) const WAITS: &str =
        "Work email and API token are not saved yet. Press Save beside the token.";

    /// The email and token the form sent, when a token is typed or the email is not the saved one: what the page's Save
    /// hands back to the boxes. Empty when nothing of the login was typed.
    pub(crate) fn typed(sent: &Form) -> Form {
        let (email, token) = (sent.one("jira_email"), sent.one("jira_token"));
        let as_saved = email.is_empty() || jira::saved().is_some_and(|login| login.email == email);
        if token.is_empty() && as_saved {
            return Form::default();
        }
        Form::from(vec![
            ("jira_email".into(), email.into()),
            ("jira_token".into(), token.into()),
        ])
    }

    /// What the two fields show: the email as typed, else the saved one; a typed token, and whether one is saved.
    pub fn data(sent: &Form) -> Value {
        json!({
            "jira_email": {"email": Self::login_of(sent).email},
            "jira_token": {"saved": jira::saved().is_some(), "typed": sent.one("jira_token")},
        })
    }

    /// The email and token as typed, an empty one taken from the saved login.
    fn login_of(sent: &Form) -> Login {
        let saved = jira::saved();
        let pick = |name: &str, kept: Option<&str>| match sent.one(name) {
            "" => kept.unwrap_or("").to_string(),
            typed => typed.to_string(),
        };
        Login {
            email: pick(
                "jira_email",
                saved.as_ref().map(|login| login.email.as_str()),
            ),
            token: pick(
                "jira_token",
                saved.as_ref().map(|login| login.token.as_str()),
            ),
        }
    }

    /// Test: the site as typed (else the saved one), the email and token as typed (else the saved ones).
    async fn test(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
        let state_dir = pages.state_dir.clone();
        let site = sent.one("jira_site").to_string();
        let email = sent.one("jira_email").to_string();
        let token = sent.one("jira_token").to_string();
        let (ok, text) =
            blocking(move || SettingsJiraLogin::test(&state_dir, &site, &email, &token))
                .await
                .unwrap_or_else(|| (false, "The test did not finish.".into()));
        pages.html("result.html", json!({"ok": ok, "said": text}))
    }

    /// Save the pair; an empty token keeps the saved one, an empty email is refused (the field holds the saved one).
    async fn save(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
        let (ok, text) = SettingsJiraLogin::save(sent.one("jira_email"), sent.one("jira_token"));
        pages.html("result.html", json!({"ok": ok, "said": text}))
    }
}
