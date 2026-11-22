//! The window's Welcome tab: `GET /api/welcome` lists what PR Watch lacks, one row each. What is checked is in
//! prw-firstrun. The guard keeps it on the computer itself: the rows name the host and what is installed.
use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use prw_firstrun::welcome::Missing;

use crate::app::App;

/// The address of the Welcome tab.
pub struct WelcomeRoutes;

impl WelcomeRoutes {
    pub fn routes() -> Router<App> {
        Router::new().route("/api/welcome", get(Self::welcome))
    }

    /// `{"rows": [{key, title, say, button, link, after}]}`, empty when nothing is missing.
    async fn welcome(app: State<App>) -> Response {
        app.0
            .work(|shared| (200, Missing::read(&shared.state_dir).answer()))
            .await
    }
}
