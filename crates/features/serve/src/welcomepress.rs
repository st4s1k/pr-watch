use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use prw_core::account::Account;
use prw_core::github::Github;
use prw_core::programs::HostPrograms;
use prw_firstrun::welcome::Missing;

use crate::app::App;

pub struct WelcomeRoutes;

impl WelcomeRoutes {
    pub fn routes() -> Router<App> {
        Router::new().route("/api/welcome", get(Self::welcome))
    }

    async fn welcome(app: State<App>) -> Response {
        app.0
            .work(|shared| {
                let github = Github::find().ok();
                (
                    200,
                    Missing::read(
                        &shared.state_dir,
                        &HostPrograms,
                        github.as_ref().map(|gh| gh as &dyn Account),
                    )
                    .answer(),
                )
            })
            .await
    }
}
