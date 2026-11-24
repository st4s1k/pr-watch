// What a caller says of the session it starts.
use super::Settings;

/// What a caller says of the session it starts: the item's size (S, M, L, XL; the settings' "by size"), a retry (Opus, high:
/// the one more session after a failed build or fix), its own settings, not the lane's (queue-add's fold question), the plan
/// sessions this build follows and the failed builds it takes over from (their answer files' names, kept in its .how for what
/// the item cost), the runner's stop (`ends`, a lane id): its coming ends the wait while paused, the session not started
/// again; `over`: ends the wait too, at each look
#[derive(Default)]
pub struct Opts<'a> {
    pub size: String,
    pub retry: bool,
    pub settings: Option<Settings>,
    pub plans: Vec<String>,
    pub before: Vec<String>,
    pub ends: String,
    pub item: String,
    pub over: Option<&'a mut dyn FnMut() -> bool>,
}

impl Opts<'_> {
    /// An `over` that ends a wait at its second look: a session that may not start at once is not waited for (queue-add's fold
    /// question)
    pub fn second_look() -> impl FnMut() -> bool {
        let mut looks = 0;
        move || {
            looks += 1;
            looks > 1
        }
    }
}
