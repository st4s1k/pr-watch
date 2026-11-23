// The Mac's notifications, as the Swift app posted them: asked for once at the app's start; one posted in the app's name by `PR Watch
// window notify` (its own process, which ends when it has posted); a click on one tells the running app what to open. They work
// only from the app's bundle, which the system knows by its identifier.
use crate::banner::Banner;
use crate::heard::Heard;
use block2::RcBlock;
use eframe::egui::Context;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_foundation::{NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use std::ptr::NonNull;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

/// How long a post waits for the system, as the Swift app did.
const WAIT: Duration = Duration::from_secs(10);

/// What `post` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posted {
    Done,
    Failed,
    /// macOS has not asked the person yet.
    NotAsked,
    /// The person turned the notifications off for the app: nothing else sends one.
    TurnedOff,
}

impl Posted {
    /// What `window notify` says when it did not post.
    pub fn said(self) -> &'static str {
        match self {
            Posted::Done => "the notification is posted",
            Posted::Failed => "the notification was not posted",
            Posted::NotAsked => "macOS has not asked yet whether PR Watch may notify",
            Posted::TurnedOff => "notifications are turned off for PR Watch",
        }
    }
}

pub struct Notifier;

impl Notifier {
    /// Asks macOS to allow alerts, sounds and badges. It asks the person the first time only.
    pub fn allow() {
        let options = UNAuthorizationOptions::Alert
            | UNAuthorizationOptions::Sound
            | UNAuthorizationOptions::Badge;
        let done = RcBlock::new(|_granted: objc2::runtime::Bool, _error: *mut NSError| {});
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(options, &done);
    }

    /// Posts one notification in the app's name and waits for the system to take it.
    pub fn post(banner: &Banner) -> Posted {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let (told, answer) = channel();
        let sent = told.clone();
        let settings = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the system hands a live settings object to its completion handler.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            let _ = sent.send(status);
        });
        center.getNotificationSettingsWithCompletionHandler(&settings);
        match answer.recv_timeout(WAIT) {
            Ok(UNAuthorizationStatus::NotDetermined) | Err(_) => return Posted::NotAsked,
            Ok(UNAuthorizationStatus::Denied) => return Posted::TurnedOff,
            Ok(_) => {}
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(if banner.title.is_empty() {
            "PR Watch"
        } else {
            &banner.title
        }));
        content.setBody(&NSString::from_str(&banner.message));
        content.setSubtitle(&NSString::from_str(&banner.subtitle));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        content
            .setTargetContentIdentifier(banner.target().map(|t| NSString::from_str(&t)).as_deref());
        if !banner.group.is_empty() {
            content.setThreadIdentifier(&NSString::from_str(&banner.group));
        }
        // the same group replaces the older notification, as terminal-notifier's -group does
        let identifier = if banner.group.is_empty() {
            format!("prw-{}", std::process::id())
        } else {
            banner.group.clone()
        };
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&identifier),
            &content,
            None,
        );
        let (added, result) = channel();
        let done = RcBlock::new(move |error: *mut NSError| {
            let _ = added.send(error.is_null());
        });
        center.addNotificationRequest_withCompletionHandler(&request, Some(&done));
        match result.recv_timeout(WAIT) {
            Ok(true) => Posted::Done,
            _ => Posted::Failed,
        }
    }

    /// A click on a notification tells the running app what it opens. Set before the app's start ends, since a click may be what
    /// started it.
    pub fn listen(heard: Sender<Heard>, wake: Context) {
        let delegate = Clicks::make(heard, wake);
        UNUserNotificationCenter::currentNotificationCenter()
            .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // the center keeps its delegate weakly: this one lives as long as the app
        std::mem::forget(delegate);
    }
}

/// What the delegate needs to tell the app.
struct Tell {
    heard: Sender<Heard>,
    wake: Context,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; this class has no Drop of its own.
    #[unsafe(super(NSObject))]
    #[name = "PRWatchNotificationClicks"]
    #[ivars = Tell]
    struct Clicks;

    unsafe impl NSObjectProtocol for Clicks {}

    unsafe impl UNUserNotificationCenterDelegate for Clicks {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            done: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            // a notification shows also while the app is in front, with its sound
            done.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &block2::DynBlock<dyn Fn()>,
        ) {
            let target = response
                .notification()
                .request()
                .content()
                .targetContentIdentifier()
                .map(|text| text.to_string());
            let tell = self.ivars();
            let _ = tell.heard.send(Heard::of(target.as_deref()));
            tell.wake.request_repaint();
            done.call(());
        }
    }
);

impl Clicks {
    fn make(heard: Sender<Heard>, wake: Context) -> Retained<Clicks> {
        let this = Clicks::alloc().set_ivars(Tell { heard, wake });
        // SAFETY: `init` of NSObject on a freshly allocated, initialised-ivars object.
        unsafe { msg_send![super(this), init] }
    }
}
