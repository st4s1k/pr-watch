use prw_core::config::Settings;
use prw_sessions::mine::Mine;
use prw_store::store::{self, Db, Store};
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::parts::BackendParts;

pub struct UsagePress;

impl UsagePress {
    fn compute(conn: &mut Db, state_dir: &StateDir, parts: &dyn BackendParts) -> Value {
        let answer = prw_sessions::usage::SessionUsage::passes(conn)
            .map_err(|why| why.line)
            .and_then(|passes| {
                prw_usage::answer::Answer::new(
                    conn,
                    state_dir,
                    parts.claude(),
                    &prw_usage::answer::RealAgyUsage,
                    clock::now(),
                    &passes,
                    &prw_errors::ErrorLog,
                )
                .json()
                .map_err(|why| why.line)
            });
        match answer {
            Ok(found) => found,
            Err(why) => json!({"ok": false, "message": why}),
        }
    }

    pub fn usage(state_dir: &StateDir, parts: &dyn BackendParts) -> (u16, Value) {
        let conn = store::open(&state_dir.db()).or_else(|_| Store::open_read(&state_dir.db()));
        match conn {
            Ok(mut conn) => (200, Self::compute(&mut conn, state_dir, parts)),
            Err(why) => (200, json!({"ok": false, "message": why.to_string()})),
        }
    }

    pub fn open_mine(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        request: &Value,
    ) -> (u16, Value) {
        let refuse = |code: u16, message: String| (code, json!({"ok": false, "message": message}));
        let key = request["key"].as_str().unwrap_or_default();
        let Some(pr) = key.parse::<PrKey>().ok().filter(|pr| !pr.repo().is_empty()) else {
            return refuse(400, "no PR named".into());
        };
        let name = pr.repo();
        let prompt = Store::open_read(&state_dir.db())
            .ok()
            .and_then(|conn| prw_reviews::View::held_prompt(&conn, key));
        let Some(prompt) = prompt else {
            return refuse(409, format!("{}: no limit holds it now", pr.shown()));
        };
        let Some(repo) = Settings::of(state_dir)
            .watched()
            .into_iter()
            .find(|repo| repo.name.as_str() == name)
        else {
            return refuse(409, format!("{name} is no repo PR Watch watches"));
        };
        let folder = match repo.your_folder_or_why() {
            Ok(folder) => folder,
            Err(why) => return refuse(409, why.to_string()),
        };
        let board = parts.board();
        match Mine::of(
            state_dir,
            parts.sessions(),
            parts.programs(),
            board.signed_in().then_some(board),
            &folder,
            &prompt,
        )
        .open(&pr)
        {
            Ok(_) => (
                200,
                json!({"ok": true, "message": format!("Your session on {} is open", pr.shown())}),
            ),
            Err(why) => refuse(409, why.into()),
        }
    }
}
