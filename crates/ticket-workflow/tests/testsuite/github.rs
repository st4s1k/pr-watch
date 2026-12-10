mod clone_protocol {
    use crate::common;

    use common::gitworld::{git, picture, remote, send};
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    fn origin_after_checkout(host: &str) -> (String, Vec<Vec<String>>) {
        let s = Sandbox::new(PRW);
        let config =
            json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "host": host}]});
        s.config(&config.to_string());
        let remote = remote(&s);
        send(&s, &[picture(&remote.head, &json!({}))]);
        let run = s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = std::path::PathBuf::from(run.out.trim());
        assert_eq!(git(&s, &folder, &["rev-parse", "HEAD"]), remote.head);
        let clone = s.state().join("checkouts").join(".repos").join("orders");
        let origin = git(&s, &clone, &["config", "remote.origin.url"]);
        (origin, s.gh_calls())
    }

    #[test]
    fn a_clone_uses_https_without_calling_gh() {
        let (origin, gh_calls) = origin_after_checkout("ghe.test");
        assert_eq!(origin, "https://ghe.test/acme/orders.git");
        assert!(gh_calls.is_empty(), "{gh_calls:?}");
        let (origin, gh_calls) = origin_after_checkout("github.com");
        assert_eq!(origin, "https://github.com/acme/orders.git");
        assert!(gh_calls.is_empty(), "{gh_calls:?}");
    }

    #[test]
    fn an_existing_ssh_checkout_keeps_its_ssh_origin() {
        let s = Sandbox::new(PRW);
        let config = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "host": "ghe.test"}]});
        s.config(&config.to_string());
        let remote = remote(&s);
        let clone = s.state().join("checkouts").join(".repos").join("orders");
        std::fs::create_dir_all(clone.parent().unwrap()).unwrap();
        git(
            &s,
            s.root(),
            &[
                "clone",
                "--quiet",
                "--no-checkout",
                "git@ghe.test:acme/orders.git",
                clone.to_str().unwrap(),
            ],
        );
        send(&s, &[picture(&remote.head, &json!({}))]);
        let run = s.prw(&["checkout", "orders", "167"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            git(&s, &clone, &["config", "remote.origin.url"]),
            "git@ghe.test:acme/orders.git"
        );
    }

    #[test]
    fn a_clone_with_no_temp_remote_never_leaves_this_computer() {
        let s = Sandbox::new(PRW);
        let config = json!({"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]});
        s.config(&config.to_string());
        s.world(&json!({"answers": []}).to_string());
        send(&s, &[picture("a000167", &json!({}))]);
        let folder = s.home().join("orders");
        let clone = s.state().join("checkouts").join(".repos").join("orders");
        let run = s.prw(&["checkout", "orders", "167"]);
        assert_ne!(run.code, 0);
        assert!(!folder.exists() && !clone.exists());
        assert!(
            run.err.contains("transport 'https' not allowed"),
            "{}",
            run.err
        );
    }
}
