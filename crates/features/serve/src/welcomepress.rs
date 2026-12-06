use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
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
                (
                    200,
                    Missing::read(
                        &shared.state_dir,
                        shared.parts.programs(),
                        shared.parts.account(),
                        shared.parts.board(),
                    )
                    .answer(),
                )
            })
            .await
    }
}
