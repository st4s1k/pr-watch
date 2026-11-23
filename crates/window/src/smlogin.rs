// The Mac's login item of this app: `SMAppService.mainApp`, as the Swift app registered it. Registered by the app's own bundle, so
// it works only from `PR Watch.app` (an app that is not in a bundle gets an error, which the caller says).
use crate::loginitem::{LoginItem, LoginState};
use crate::systemerror::SystemError;
use objc2_service_management::{SMAppService, SMAppServiceStatus};

pub struct SmLogin;

impl LoginItem for SmLogin {
    fn state(&self) -> LoginState {
        // SAFETY: a plain query of the system's service for this app.
        let status = unsafe { SMAppService::mainAppService().status() };
        match status {
            SMAppServiceStatus::Enabled => LoginState::On,
            SMAppServiceStatus::RequiresApproval => LoginState::NeedsApproval,
            _ => LoginState::Off,
        }
    }

    fn register(&self) -> Result<(), SystemError> {
        // SAFETY: as `state`.
        unsafe { SMAppService::mainAppService().registerAndReturnError() }
            .map_err(|error| SystemError::Login(error.to_string()))
    }

    fn unregister(&self) -> Result<(), SystemError> {
        // SAFETY: as `state`.
        unsafe { SMAppService::mainAppService().unregisterAndReturnError() }
            .map_err(|error| SystemError::Login(error.to_string()))
    }

    fn open_settings(&self) {
        // SAFETY: opens System Settings; no state of ours.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}
