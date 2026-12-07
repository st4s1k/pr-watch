use prw_install::hook::Hook;
use prw_install::rules::Rules;
use prw_types::statedir::StateDir;

pub(crate) struct Claude<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Claude<'a> {
    pub(crate) fn new(state_dir: &'a StateDir) -> Self {
        Self { state_dir }
    }

    pub(crate) fn lines(&self, dry: bool) -> Vec<String> {
        let hook = if Hook::on() {
            match Hook::new(self.state_dir).change(false, dry) {
                Ok(done) => format!("waiting-PRs hook: {}", done.status),
                Err(why) => format!("the waiting-PRs hook was not changed: {why}"),
            }
        } else {
            "waiting-PRs hook: absent".into()
        };
        let rules = match Rules::new(self.state_dir).switch(dry) {
            Ok(0) => "permission rules: none of the old ones".into(),
            Ok(count) => format!("permission rules: {count} old ones replaced by prw's"),
            Err(why) => format!("the permission rules were not changed: {why}"),
        };
        vec![hook, rules]
    }
}
