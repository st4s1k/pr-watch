#![cfg(target_os = "macos")]
// A click on the Dock icon (part 35b): winit's application delegate has no `applicationShouldHandleReopen:hasVisibleWindows:`,
// so `Dock::listen` adds it. Here a delegate class named as winit's stands in for it, and the message macOS sends on a Dock click
// is sent to an instance: the click reaches the window and the answer is YES. No window opens and no event loop runs.
use eframe::egui::Context;
use objc2::runtime::{AnyObject, Bool, ClassBuilder, NSObject};
use objc2::{msg_send, sel, ClassType};
use prw_window::dock::Dock;
use prw_window::presence::Knock;
use std::sync::mpsc::channel;

#[test]
fn a_click_on_the_dock_icon_reaches_the_window_through_the_delegate() {
    let builder = ClassBuilder::new(c"WinitApplicationDelegate", NSObject::class())
        .expect("the stand-in delegate class");
    let class = builder.register();
    let (clicks, heard) = channel();
    assert!(
        Dock::listen(clicks, Context::default()),
        "the method is added to the delegate"
    );
    assert!(
        class.responds_to(sel!(applicationShouldHandleReopen:hasVisibleWindows:)),
        "the delegate answers the Dock's message"
    );
    let delegate: *mut AnyObject = unsafe { msg_send![class, new] };
    let answer: Bool = unsafe {
        msg_send![delegate, applicationShouldHandleReopen: delegate, hasVisibleWindows: Bool::NO]
    };
    assert!(answer.as_bool(), "macOS may go on with its own reopen");
    assert_eq!(
        heard.try_recv(),
        Ok(Knock::Reopen),
        "the click is sent to the window"
    );
}

#[test]
fn cmd_q_is_cancelled_in_the_delegate_and_sent_to_the_window_as_a_quit() {
    let builder = ClassBuilder::new(c"WinitApplicationDelegate", NSObject::class())
        .expect("the stand-in delegate class");
    let class = builder.register();
    let (clicks, heard) = channel();
    assert!(Dock::listen(clicks, Context::default()));
    assert!(class.responds_to(sel!(applicationShouldTerminate:)));
    let delegate: *mut AnyObject = unsafe { msg_send![class, new] };
    let answer: usize = unsafe { msg_send![delegate, applicationShouldTerminate: delegate] };
    assert_eq!(
        answer, 0,
        "NSTerminateCancel: the window's own Quit ends the app"
    );
    assert_eq!(heard.try_recv(), Ok(Knock::Quit));
}
