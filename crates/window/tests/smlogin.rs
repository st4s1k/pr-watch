use prw_window::loginitem::{LoginItem, LoginState};
use prw_window::smlogin::{login_state, map_service_result, SmLogin};
use prw_window::systemerror::SystemError;
use smappservice_rs::{ServiceManagementError, ServiceStatus};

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

#[test]
fn map_service_result_turns_service_errors_into_login_errors() {
    assert!(map_service_result(Ok(())).is_ok());
    let err = map_service_result(Err(ServiceManagementError::InvalidSignature)).unwrap_err();
    assert_eq!(
        err.to_string(),
        SystemError::Login(ServiceManagementError::InvalidSignature.to_string()).to_string()
    );
}

#[test]
fn smlogin_register_uses_safe_app_service_without_unsafe() {
    let source = include_str!("../src/smlogin.rs");
    let body = method_body(source, "fn register(&self) -> Result<(), SystemError>");
    assert!(
        !body.contains("unsafe"),
        "SmLogin::register must not use unsafe: {body}"
    );
    assert!(body.contains("AppService::new(ServiceType::MainApp).register()"));
}

#[test]
fn smlogin_unregister_uses_safe_app_service_without_unsafe() {
    let source = include_str!("../src/smlogin.rs");
    let body = method_body(source, "fn unregister(&self) -> Result<(), SystemError>");
    assert!(
        !body.contains("unsafe"),
        "SmLogin::unregister must not use unsafe: {body}"
    );
    assert!(body.contains("AppService::new(ServiceType::MainApp).unregister()"));
    let err = map_service_result(Err(ServiceManagementError::JobNotFound)).unwrap_err();
    assert_eq!(
        err.to_string(),
        SystemError::Login(ServiceManagementError::JobNotFound.to_string()).to_string()
    );
}

#[test]
fn smlogin_open_settings_is_safe_and_module_forbids_unsafe_code() {
    let source = include_str!("../src/smlogin.rs");
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "smlogin.rs must forbid unsafe_code"
    );
    assert!(
        !source.contains("objc2_service_management"),
        "smlogin.rs must not import raw objc2_service_management"
    );
    let body = method_body(source, "fn open_settings(&self)");
    assert!(
        !body.contains("unsafe"),
        "SmLogin::open_settings must not use unsafe: {body}"
    );
    assert!(body.contains("AppService::open_system_settings_login_items()"));
}
