use prw_core::cli::loginends::LoginEnds;
use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::log::OrLog;
use prw_core::notify::Notice;
use prw_store::{keep, store};
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::teller::Teller;

pub(crate) struct LoginEndsNotice;

impl LoginEndsNotice {
    const KIND: &'static str = "login-ends-told";
    const KEY: &'static str = "claude";

    pub(crate) fn tell(state_dir: &StateDir, now: i64, teller: &Teller<'_>) {
        if !teller.can_tell() {
            return;
        }
        let net = Providers::new(state_dir);
        if !net.wanted() || !net.used_clis().contains(&Cli::Claude) {
            return;
        }
        let LoginStatus::SignedIn(_, Some(end)) = net.login_status_for(Cli::Claude) else {
            return;
        };
        let Some(words) = LoginEnds::words(end, now) else {
            return;
        };
        let day = clock::day(now);
        let Ok(conn) = store::open(&state_dir.db()) else {
            return;
        };
        let keep = keep::Keep::on(&conn);
        if keep
            .note_get(Self::KIND, Self::KEY)
            .ok()
            .flatten()
            .as_deref()
            == Some(day.as_str())
        {
            return;
        }
        let notice = Notice {
            message: format!("{words}. Run claude auth login before then."),
            ..Notice::default()
        };
        teller.main(&[notice]);
        keep.note_put(Self::KIND, Self::KEY, &day)
            .or_log("login-ends-told note");
    }
}
