use super::*;
use prw_window::wake::Wake;
use serde_json::json;
use testkit::Sandbox;

#[test]
fn folders_list_pr_checkouts_first_then_settings_folders_then_home() {
    let s = Sandbox::answering(&json!([]));
    let state_dir = StateDir::new(s.state());
    let checkouts = state_dir.checkouts();
    let settings = s.root().join("orders-clone");
    std::fs::create_dir_all(&settings).unwrap();
    for dir in ["orders-12", "shop-3", ".repos/orders", "tickets/orders-T-1"] {
        std::fs::create_dir_all(checkouts.join(dir)).unwrap();
    }
    s.config(
        &json!({"repos": [{"repo": "acme/orders", "name": "orders", "folder": settings}]})
            .to_string(),
    );
    let folders = LocalTerminal::new(state_dir, Wake::default()).folders();

    let mut shown: Vec<_> = folders
        .iter()
        .map(|folder| (folder.label.clone(), folder.repo.clone(), folder.pr))
        .collect();
    shown.sort_by_key(|(label, _, _)| label.clone());
    let pr_labels: Vec<_> = folders
        .iter()
        .take_while(|folder| folder.pr.is_some())
        .map(|folder| folder.label.as_str())
        .collect();
    assert_eq!(pr_labels.len(), 2, "{shown:?}");
    assert!(pr_labels.contains(&"orders #12") && pr_labels.contains(&"shop #3"));
    let rest: Vec<_> = folders.iter().skip(2).map(|f| f.label.as_str()).collect();
    assert_eq!(rest.first(), Some(&"orders"), "{shown:?}");
    assert!(rest.iter().all(|label| !label.contains(".repos")));
    let order = folders.iter().find(|f| f.label == "orders #12").unwrap();
    assert_eq!(order.repo.as_deref(), Some("orders"));
    assert_eq!(order.path, checkouts.join("orders-12"));
}

#[test]
fn a_checkout_folder_that_is_gone_is_not_listed() {
    let s = Sandbox::answering(&json!([]));
    let state_dir = StateDir::new(s.state());
    let checkouts = state_dir.checkouts();
    std::fs::create_dir_all(checkouts.join("orders-12")).unwrap();
    std::fs::write(checkouts.join("orders-13"), "a file, not a folder").unwrap();
    let folders = LocalTerminal::new(state_dir, Wake::default()).folders();
    let labels: Vec<_> = folders.iter().map(|f| f.label.as_str()).collect();
    assert!(labels.contains(&"orders #12"), "{labels:?}");
    assert!(!labels.contains(&"orders #13"), "{labels:?}");
}
