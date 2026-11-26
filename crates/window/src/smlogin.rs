use crate::loginitem::{LoginItem, LoginState};
use crate::systemerror::SystemError;
use objc2_service_management::{SMAppService, SMAppServiceStatus};

pub struct SmLogin;

impl LoginItem for SmLogin {
    fn state(&self) -> LoginState {
        let status = unsafe { SMAppService::mainAppService().status() };
        match status {
            SMAppServiceStatus::Enabled => LoginState::On,
            SMAppServiceStatus::RequiresApproval => LoginState::NeedsApproval,
            _ => LoginState::Off,
        }
    }

    fn register(&self) -> Result<(), SystemError> {
        unsafe { SMAppService::mainAppService().registerAndReturnError() }
            .map_err(|error| SystemError::Login(error.to_string()))
    }

    fn unregister(&self) -> Result<(), SystemError> {
        unsafe { SMAppService::mainAppService().unregisterAndReturnError() }
            .map_err(|error| SystemError::Login(error.to_string()))
    }

    fn open_settings(&self) {
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}
