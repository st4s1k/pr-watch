use crate::loginitem::{LoginItem, LoginState};
use crate::systemerror::SystemError;
use objc2_service_management::SMAppService;
use smappservice_rs::{AppService, ServiceManagementError, ServiceStatus, ServiceType};

pub struct SmLogin;

pub fn login_state(status: ServiceStatus) -> LoginState {
    match status {
        ServiceStatus::Enabled => LoginState::On,
        ServiceStatus::RequiresApproval => LoginState::NeedsApproval,
        ServiceStatus::NotRegistered | ServiceStatus::NotFound => LoginState::Off,
    }
}

pub fn map_service_result(result: Result<(), ServiceManagementError>) -> Result<(), SystemError> {
    result.map_err(|error| SystemError::Login(error.to_string()))
}

impl LoginItem for SmLogin {
    fn state(&self) -> LoginState {
        login_state(AppService::new(ServiceType::MainApp).status())
    }

    fn register(&self) -> Result<(), SystemError> {
        map_service_result(AppService::new(ServiceType::MainApp).register())
    }

    fn unregister(&self) -> Result<(), SystemError> {
        unsafe { SMAppService::mainAppService().unregisterAndReturnError() }
            .map_err(|error| SystemError::Login(error.to_string()))
    }

    fn open_settings(&self) {
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}
