use super::Gh;
use std::ffi::OsStr;

fn said(host: &str, args: &[&str]) -> (Vec<String>, Option<String>) {
    let args: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    let command = Gh {
        program: "gh".into(),
    }
    .command(host, &args);
    let host_env = command
        .get_envs()
        .find(|(name, _)| *name == OsStr::new("GH_HOST"))
        .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()));
    let args = command.get_args().map(|a| a.to_string_lossy().into_owned());
    (args.collect(), host_env)
}

#[test]
fn a_release_download_names_the_host_by_environment_not_by_flag() {
    let (args, host_env) = said("git.example.com", &["release", "download", "v1"]);
    assert!(!args.iter().any(|arg| arg == "--hostname"));
    assert_eq!(host_env.as_deref(), Some("git.example.com"));
}

#[test]
fn api_and_auth_take_the_hostname_flag() {
    let (args, host_env) = said("git.example.com", &["api", "user"]);
    assert_eq!(args, ["api", "user", "--hostname", "git.example.com"]);
    assert_eq!(host_env, None);
}

#[test]
fn github_com_adds_nothing() {
    let (args, host_env) = said("github.com", &["release", "download"]);
    assert_eq!(args, ["release", "download"]);
    assert_eq!(host_env, None);
}

#[test]
fn gh_what_cuts_the_repo() {
    let what = |args: &[&str]| {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        Gh::what(&args)
    };
    assert_eq!(
        what(&["api", "repos/acme/orders/pulls/12/reviews?per_page=100"]),
        "api reviews"
    );
    assert_eq!(what(&["api", "repos/acme/orders"]), "api repos");
    assert_eq!(what(&["api", "graphql", "-f", "query=x"]), "api graphql");
    assert_eq!(what(&["api", "orgs/acme"]), "api orgs");
    assert_eq!(
        what(&["pr", "view", "12", "--repo", "acme/orders"]),
        "pr view"
    );
    assert_eq!(what(&["--version"]), "");
}
