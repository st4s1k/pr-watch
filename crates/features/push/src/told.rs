//! The word to the session that holds the PR once its fixes are pushed: what PR Watch did, and what is left for the
//! session. PR Watch never resolves a thread: the session settles them itself.

use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_pr::engine::Ctx;
use prw_sessions::tell;

/// The rule of the pr-fix skill for the threads after a push.
const SETTLE: &str = "resolve the threads that are fixed with `prw resolve`, and keep open, with a reply saying why, the ones you disagree with or that wait on something";

/// The text: the push, the items it fixed, and the threads to settle.
fn text(key: &PrKey, head: &str, ids: &[String]) -> String {
    let (repo, number) = (key.repo(), key.number());
    let fixes = if ids.is_empty() {
        String::new()
    } else {
        format!(", which fixes {}", ids.join(", "))
    };
    format!(
        "PR Watch pushed {}{fixes}, and posted your replies. Now {SETTLE}. `prw threads {repo} {number}` lists them with their ids.",
        head.get(..7).unwrap_or(head)
    )
}

/// Tell the session that holds the PR, if one does, that its fixes are pushed. A word that did not arrive is only logged.
pub fn pushed(ctx: &Ctx, state_dir: &StateDir, key: &str, (head, ids): (&str, &[String])) {
    let (Some(session), Ok(named)) = (tell::holder(ctx.conn, key), key.parse::<PrKey>()) else {
        return;
    };
    if let Err(why) = tell::send(state_dir, &session, &text(&named, head, ids)) {
        log::action(&format!(
            "{key}: the session {} was not told of the push: {why}",
            session.id
        ));
    }
}
