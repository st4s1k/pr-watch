// dev-git-hook: the four git hooks in one program (githooks.rs). It runs as the name it is linked as in state/git-hooks/:
// commit-msg <message file>, pre-commit, pre-push (git's stdin), post-merge. The exit status is the hook's.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    std::process::exit(prw_dev::githooks::GitHooks::main(&args[0], &args[1..]));
}
