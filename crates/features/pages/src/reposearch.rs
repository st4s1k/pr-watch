//! Settings' repo search: the repos you can see on your GitHub host that have the words in their name, each a button
//! that adds a row to the Repos list. The list of repos is the first run's (`prw_firstrun::repos::Seen::kept`).
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use prw_firstrun::repos;
use serde_json::{json, Value};

use crate::look::Pages;
use crate::settings::{blocking, SettingsPage};
use crate::Error;

const SHOWN: usize = 30;

/// The repo search of Settings.
pub struct RepoSearch;

impl RepoSearch {
    pub fn routes() -> Router<Pages> {
        Router::new().route("/settings/repos/search", get(Self::search))
    }

    /// The found repos `{repo, private}` with the words in their name, at most `SHOWN`; Err says why gh did not answer.
    async fn find(host: String, words: String) -> Result<(Vec<Value>, usize), Error> {
        let list = blocking(move || repos::Seen::kept(&host).map_err(Error::from))
            .await
            .unwrap_or(Err(Error::GhStopped))?;
        let words = words.to_lowercase();
        let all: Vec<&repos::Seen> = list
            .iter()
            .filter(|one| !words.is_empty() && one.repo.to_lowercase().contains(&words))
            .collect();
        let shown = all
            .iter()
            .take(SHOWN)
            .map(|one| json!({"repo": one.repo, "private": one.private}))
            .collect();
        Ok((shown, all.len()))
    }

    async fn search(
        State(pages): State<Pages>,
        Query(query): Query<HashMap<String, String>>,
    ) -> Response {
        let host = SettingsPage::new(&pages)
            .doc()
            .ok()
            .and_then(|doc| doc.raw["github_host"].as_str().map(String::from))
            .filter(|host| !host.is_empty())
            .unwrap_or_else(|| "github.com".into());
        let words = query.get("q").map_or("", |q| q.trim()).to_string();
        let (found, more, error) = match Self::find(host, words.clone()).await {
            Ok((found, total)) => (found, total.saturating_sub(SHOWN), String::new()),
            Err(said) => (Vec::new(), 0, said.to_string()),
        };
        pages.html(
            "settings_repo_found.html",
            json!({"found": found, "more": more, "error": error, "words": words}),
        )
    }
}
