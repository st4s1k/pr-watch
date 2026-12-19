use crate::awake::Activity;
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
use std::any::Any;

pub struct ProcessActivity;

impl Activity for ProcessActivity {
    fn begin(&self, reason: &str) -> Box<dyn Any> {
        Box::new(
            NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
                &NSString::from_str(reason),
            ),
        )
    }
}
