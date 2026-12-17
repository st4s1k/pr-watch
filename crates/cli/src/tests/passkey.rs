use serde_json::json;

use super::*;

fn state(name: &str) -> StateDir {
    let folder = std::env::temp_dir().join(format!("prw-passkey-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(&folder);
    let config = json!({"repos": [{"repo": "acme/orders", "name": "orders", "folder": folder}]});
    std::fs::write(state_dir.config(), config.to_string()).unwrap();
    state_dir
}

#[test]
fn a_pass_key_is_the_repos_short_name_and_number_without_a_login() {
    let state_dir = state("short");
    let key = PassKey {
        state_dir: &state_dir,
    };
    for said in ["orders", "acme/orders"] {
        let pr = PrKey::said(said, "167").unwrap();
        assert_eq!(key.of(&pr).as_deref(), Some("orders#167"), "{said}");
    }
}

#[test]
fn a_repo_that_is_not_watched_has_no_pass_key() {
    let state_dir = state("unwatched");
    let key = PassKey {
        state_dir: &state_dir,
    };
    let pr = PrKey::said("billing", "5").unwrap();
    assert_eq!(key.of(&pr), None);
}
