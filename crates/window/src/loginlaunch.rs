const OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");
const LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");

pub struct LoginLaunch;

impl LoginLaunch {
    pub fn is(event_id: u32, property: Option<u32>) -> bool {
        event_id == OPEN_APPLICATION && property == Some(LOGIN_ITEM)
    }

    #[cfg(target_os = "macos")]
    pub fn detect() -> bool {
        use objc2_foundation::NSAppleEventManager;
        const PROPERTY: u32 = u32::from_be_bytes(*b"prdt");
        let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
            return false;
        };
        let property = event
            .paramDescriptorForKeyword(PROPERTY)
            .map(|descriptor| descriptor.enumCodeValue());
        Self::is(event.eventID(), property)
    }
}
