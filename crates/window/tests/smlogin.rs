use prw_window::loginitem::{LoginItem, LoginState};
use prw_window::smlogin::{login_state, SmLogin};
use smappservice_rs::ServiceStatus;

fn method_body<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("missing `{signature}` in smlogin.rs"));
    let rest = &source[start..];
    let end = rest
        .find("\n    fn ")
        .or_else(|| rest.find("\n}"))
        .unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn login_state_maps_all_service_statuses() {
    assert_eq!(login_state(ServiceStatus::Enabled), LoginState::On);
    assert_eq!(
        login_state(ServiceStatus::RequiresApproval),
        LoginState::NeedsApproval
    );
    assert_eq!(login_state(ServiceStatus::NotRegistered), LoginState::Off);
    assert_eq!(login_state(ServiceStatus::NotFound), LoginState::Off);
}

#[test]
fn smlogin_state_reads_main_app_status_without_unsafe() {
    let source = include_str!("../src/smlogin.rs");
    let body = method_body(source, "fn state(&self) -> LoginState");
    assert!(
        !body.contains("unsafe"),
        "SmLogin::state must not use unsafe: {body}"
    );
    assert_eq!(SmLogin.state(), LoginState::Off);
}
