use super::TestEnv;

#[test]
fn release_gate_ignores_env_override_even_when_set() {
    std::env::set_var("PRW_GITHUB_API", "http://127.0.0.1:9999");

    assert_eq!(TestEnv::var_when(false, "PRW_GITHUB_API"), None);
    assert!(!TestEnv::is_set_when(false, "PRW_GITHUB_API"));

    assert_eq!(
        TestEnv::var_when(true, "PRW_GITHUB_API").as_deref(),
        Some("http://127.0.0.1:9999")
    );
    assert!(TestEnv::is_set_when(true, "PRW_GITHUB_API"));
    assert_eq!(
        TestEnv::var("PRW_GITHUB_API").as_deref(),
        Some("http://127.0.0.1:9999")
    );
    assert!(TestEnv::is_set("PRW_GITHUB_API"));

    std::env::remove_var("PRW_GITHUB_API");
    assert_eq!(TestEnv::var_when(true, "PRW_GITHUB_API"), None);
    assert!(!TestEnv::is_set_when(true, "PRW_GITHUB_API"));
}
