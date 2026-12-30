use std::fs;
use testprograms::{AccountHome, RunHome};

#[test]
fn the_account_home_comes_from_the_account_not_from_home() {
    let Some(real) = AccountHome::path() else {
        return;
    };
    assert!(real.is_absolute(), "{}", real.display());
    assert!(real.is_dir(), "{}", real.display());
}

#[test]
fn a_run_home_is_named_by_its_owner_and_holds_a_git_identity() {
    let temp = std::env::temp_dir().join(format!("prw-home-run-{}", std::process::id()));
    fs::create_dir_all(&temp).unwrap();
    let home = RunHome::make(&temp, 4242).unwrap();
    assert_eq!(home.dir(), temp.join("prw-run-home-4242"));
    let config = fs::read_to_string(home.dir().join(".gitconfig")).unwrap();
    assert!(config.contains("email"), "{config}");
    let _ = fs::remove_dir_all(&temp);
}

#[test]
fn a_run_home_sets_home_and_keeps_the_toolchain_homes_of_the_real_one() {
    let temp = std::env::temp_dir().join(format!("prw-home-env-{}", std::process::id()));
    fs::create_dir_all(&temp).unwrap();
    let home = RunHome::make(&temp, 1).unwrap();
    let real = std::path::Path::new("/real/me");
    let pairs = home.env(Some(real), None, Some("/set/rustup".into()));
    let get = |name: &str| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(get("HOME"), Some(home.dir().into()));
    assert_eq!(get("USERPROFILE"), Some(home.dir().into()));
    assert_eq!(get("CARGO_HOME"), Some(real.join(".cargo").into()));
    assert_eq!(get("RUSTUP_HOME"), Some("/set/rustup".into()));
    let _ = fs::remove_dir_all(&temp);
}

fn has_unsafe_token(line: &str) -> bool {
    let mut rest = line;
    while let Some(pos) = rest.find("unsafe") {
        let before_ok = pos == 0
            || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && rest.as_bytes()[pos - 1] != b'_';
        let after = &rest[pos + "unsafe".len()..];
        let after_ok = after
            .as_bytes()
            .first()
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if before_ok && after_ok {
            let trimmed_after = after.trim_start();
            if trimmed_after.starts_with('{')
                || trimmed_after.starts_with("fn ")
                || trimmed_after.starts_with("impl ")
                || trimmed_after.starts_with("trait ")
            {
                return true;
            }
        }
        rest = after;
    }
    false
}

#[test]
fn accounthome_avoids_unsafe_zeroed_init() {
    let source = include_str!("../src/accounthome.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("mem::zeroed") && has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "accounthome.rs must not use unsafe std::mem::zeroed, found: {hits:?}"
    );
    #[cfg(unix)]
    {
        let real = AccountHome::path().expect("unix account home path");
        assert!(real.is_absolute(), "{}", real.display());
        assert!(real.is_dir(), "{}", real.display());
    }
}

#[test]
fn accounthome_uses_safe_user_lookup_without_getpwuid_r() {
    let source = include_str!("../src/accounthome.rs");
    assert!(
        !source.contains("getpwuid_r"),
        "accounthome.rs must not call libc::getpwuid_r directly"
    );
    #[cfg(unix)]
    {
        use uzers::os::unix::UserExt;
        let expected = uzers::get_user_by_uid(uzers::get_current_uid())
            .expect("current unix user")
            .home_dir()
            .to_path_buf();
        let real = AccountHome::path().expect("unix account home path");
        assert_eq!(real, expected);
        assert!(real.is_absolute(), "{}", real.display());
        assert!(real.is_dir(), "{}", real.display());
    }
}

#[test]
fn accounthome_has_no_unsafe_code_or_raw_cstr_and_forbids_unsafe() {
    let source = include_str!("../src/accounthome.rs");
    assert!(
        !source.contains("CStr::from_ptr"),
        "accounthome.rs must not read raw CStr pointers"
    );
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "accounthome.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "accounthome.rs must forbid unsafe_code"
    );
    #[cfg(unix)]
    {
        let real = AccountHome::path().expect("unix account home path");
        assert!(real.is_absolute(), "{}", real.display());
        assert!(real.is_dir(), "{}", real.display());
    }
}
