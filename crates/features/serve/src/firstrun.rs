//! What the htmx pages need from the server: the first check (the check loop checks once and the steps it kept are
//! read), the status the cards are drawn from, the built-in presets and the coffee line, both beside the page's folder.
use std::path::PathBuf;
use std::sync::Arc;

use prw_pages::{Cards, Setup, Tickets};
use serde_json::json;

use crate::app::App;

/// The first check the htmx pages need.
pub struct FirstRun;

impl FirstRun {
    /// The install folder: the page's folder is `dashboard/` in it.
    fn install_dir(app: &App) -> PathBuf {
        app.shared
            .pages
            .parent()
            .map_or_else(PathBuf::new, PathBuf::from)
    }

    pub fn setup(app: &App) -> Setup {
        let (watcher, state_dir) = (app.shared.watcher.clone(), app.shared.state_dir.clone());
        let (shared, on_phone) = (app.shared.clone(), app.shared.clone());
        let (state, cards) = (app.shared.clone(), app.shared.clone());
        Setup {
            // the band's status: the last read while under 10 s old, else a fresh one
            status: Arc::new(move || {
                let fresh = || crate::cards::CardRoutes::read_state(&cards);
                cards
                    .last
                    .recent()
                    .map_or_else(fresh, Ok)
                    .map_err(Into::into)
            }),
            phone_state: Arc::new(move || state.phone.answer(&state)),
            phone_switch: Arc::new(move |on| {
                let shared = on_phone.clone();
                Box::pin(async move {
                    let request = json!({"on": on});
                    shared
                        .phone
                        .switch(&shared, crate::routes::Routes::router, &request)
                        .await
                })
            }),
            first_check: Arc::new(move || {
                let (watcher, state_dir) = (watcher.clone(), state_dir.clone());
                Box::pin(async move {
                    let said = watcher.check_now().await;
                    json!({
                        "ok": said["ok"], "message": said["message"],
                        "steps": prw_loop::Steps::new(&state_dir).shown(),
                    })
                })
            }),
            uninstall: Arc::new(move |keep| {
                let ask = prw_install::uninstall::Ask {
                    keep,
                    dry: false,
                    leave_app: false,
                };
                let shared = shared.clone();
                Box::pin(async move {
                    let done = crate::installpress::InstallPress::run(shared, ask).await?;
                    Ok(json!({"lines": done.lines, "left": done.left}))
                })
            }),
            presets: Self::install_dir(app)
                .join("presets")
                .join("default-presets.json"),
            support: Self::install_dir(app).join("support.json"),
            docs: prw_updates::Look::docs_base(),
            tickets: Tickets {
                instructions: |state_dir| prw_tickets::Instructions { state_dir }.listed(),
                add_instruction: |state_dir, asked| {
                    prw_tickets::Instructions { state_dir }
                        .add(asked)
                        .map_err(Into::into)
                },
                edit_instruction: |state_dir, asked| {
                    prw_tickets::Instructions { state_dir }
                        .edit(asked)
                        .map_err(Into::into)
                },
                remove_instruction: |state_dir, asked| {
                    prw_tickets::Instructions { state_dir }
                        .remove(asked)
                        .map_err(Into::into)
                },
                choose_mine: |state_dir, asked| {
                    prw_tickets::Instructions { state_dir }
                        .choose_mine(asked)
                        .map_err(Into::into)
                },
                jira_moves: |state_dir, conn, fresh| {
                    prw_tickets::Statuses { state_dir }.shown(conn, fresh)
                },
            },
            cards: Cards {
                band: prw_cards::mineband::MineBand::band,
                has: prw_cards::mineband::MineBand::has,
            },
        }
    }
}
