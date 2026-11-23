// Whether the system opened the app because the person logged in: the app then opens no window, only its icon. The system says so in
// the Apple event that opens the app (an "open application" event whose property is "launched as a login item").
// `NSAppleEventManager` has that event only while the system hands it over, which is while the app starts.

/// The four-character codes of that event: `aevt`/`oapp` is "open application", `prdt` its property, `lgit` "login item".
const OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");
const LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");

pub struct LoginLaunch;

impl LoginLaunch {
    /// Is an event with this id and this property value the system opening the app at login?
    pub fn is(event_id: u32, property: Option<u32>) -> bool {
        event_id == OPEN_APPLICATION && property == Some(LOGIN_ITEM)
    }

    /// Reads the event being handled now. Call it while the app starts; later there is none, and the answer is no.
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
