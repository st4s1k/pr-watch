//! The words of Settings: the switch words (`auto-fix-on`, `auto-review-off orders`, ...), `auto-review-hours`,
//! `notify-test`, `switches <repo> <pr>`, `config <key>`, `rules` and `read refs ...`. What each does is in prw-settings.
//! `auto-review-hours` and `read refs` are parsed in prw-core (`Hours`, `Refs`).

use prw_core::action::{Hours, Parsed, Refs};
use prw_core::notify;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Args, Reply};
use prw_settings::{permissions, prswitches, refsread, set, switches, value};

/// A switch word: `<id>-on` or `<id>-off`.
pub fn is_switch(word: &str) -> bool {
    switches::of_word(word).is_some()
}

pub fn switch(state_dir: &StateDir, word: &str, rest: &[&str]) -> Reply {
    let (found, on) =
        switches::of_word(word).ok_or_else(|| usage(format!("{word} is not a switch")))?;
    if rest.len() > 1 {
        return Err(usage(format!("{word} [<repo>]")));
    }
    switches::flip(state_dir, found, on, rest.first().copied(), &set::by(word))
        .map(|line| format!("{line}\n"))
        .map_err(refused)
}

pub fn hours(state_dir: &StateDir, said: Parsed<Hours>) -> Reply {
    switches::hours(state_dir, said?, &set::by("auto-review-hours"))
        .map(|line| format!("{line}\n"))
        .map_err(refused)
}

/// `notify-on`, `notify-off` are switch words; this is the test notification.
pub fn notify_test() -> Reply {
    notify::send(
        "PR Watch",
        "Notifications work: one for each new PR event.",
        "",
    );
    Ok("test notification sent\n".into())
}

pub fn pr_switches(state_dir: &StateDir, args: &Args, repo: &str, number: &str) -> Reply {
    let number: u64 = number
        .parse()
        .map_err(|_| usage("switches <repo> <pr> [--json]"))?;
    let shown = prswitches::read(state_dir, &PrKey::new(repo, number)).map_err(refused)?;
    Ok(if args.json() {
        prw_core::wire::json(shown)
    } else {
        prswitches::lines(&shown)
    })
}

pub fn config(state_dir: &StateDir, key: &str) -> Reply {
    value::get(state_dir, key).map_err(refused)
}

pub fn rules(args: &Args) -> Reply {
    let rules = permissions::rules();
    Ok(if args.json() {
        prw_core::wire::json(serde_json::json!({"rules": rules}))
    } else {
        rules.iter().map(|rule| format!("{rule}\n")).collect()
    })
}

pub fn read_refs(state_dir: &StateDir, args: &Args, said: Parsed<Refs>) -> Reply {
    refsread::run(state_dir, args.json(), said?)
        .map_err(|(code, line)| prw_core::wire::Failure { code, line })
}
