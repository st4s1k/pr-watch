#![allow(unsafe_code)]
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
use prw_window::banner::Banner;
use prw_window::heard::Heard;
use std::ptr::NonNull;
use std::sync::mpsc::{sync_channel, SyncSender};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posted {
    Done,
    Failed,
    NotAsked,
    TurnedOff,
}

impl Posted {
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
    pub fn allow() {
        let options = UNAuthorizationOptions::Alert
            | UNAuthorizationOptions::Sound
            | UNAuthorizationOptions::Badge;
        let done = RcBlock::new(|_granted: objc2::runtime::Bool, _error: *mut NSError| {});
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(options, &done);
    }

    pub fn post(banner: &Banner) -> Posted {
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let (told, answer) = sync_channel(1);
        let sent = told.clone();
        let settings = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            if let Err(why) = sent.try_send(status) {
                tracing::debug!(%why, "notifier: settings receiver dropped before status");
            }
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
        let (added, result) = sync_channel(1);
        let done = RcBlock::new(move |error: *mut NSError| {
            if let Err(why) = added.try_send(error.is_null()) {
                tracing::debug!(%why, "notifier: add receiver dropped before result");
            }
        });
        center.addNotificationRequest_withCompletionHandler(&request, Some(&done));
        match result.recv_timeout(WAIT) {
            Ok(true) => Posted::Done,
            _ => Posted::Failed,
        }
    }

    pub fn listen(heard: SyncSender<Heard>, wake: Context) {
        let delegate = Clicks::make(heard, wake);
        UNUserNotificationCenter::currentNotificationCenter()
            .setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        std::mem::forget(delegate);
    }
}

struct Tell {
    heard: SyncSender<Heard>,
    wake: Context,
}

define_class!(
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
            if let Err(why) = tell.heard.try_send(Heard::of(target.as_deref())) {
                tracing::debug!(%why, "notifier: click channel full or closed");
            }
            tell.wake.request_repaint();
            done.call(());
        }
    }
);

impl Clicks {
    fn make(heard: SyncSender<Heard>, wake: Context) -> Retained<Clicks> {
        let this = Clicks::alloc().set_ivars(Tell { heard, wake });
        unsafe { msg_send![super(this), init] }
    }
}
