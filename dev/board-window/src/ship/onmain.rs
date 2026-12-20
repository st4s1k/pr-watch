use super::git::Git;

pub struct OnMain;

impl OnMain {
    pub fn refusal(git: &dyn Git, sha: &str) -> Option<String> {
        if let Some(tree) = git.rebase_stopped(sha) {
            return Some(format!(
                "a rebase is stopped in {tree}: finish or abort it, then ship."
            ));
        }
        git.on_main(sha).then(|| {
            format!(
                "{sha} is on main already: nothing to ship. A rebase may have stopped; finish it, then ship the new HEAD."
            )
        })
    }
}
