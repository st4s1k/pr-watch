#![cfg(target_os = "macos")]
// A click on the Dock icon (part 35b): winit's application delegate has no `applicationShouldHandleReopen:hasVisibleWindows:`,
// so `Dock::listen` adds it. Here a delegate class named as winit's stands in for it, and the message macOS sends on a Dock click
// is sent to an instance: the click reaches the window and the answer is YES. No window opens and no event loop runs.
use eframe::egui::Context;
use objc2::runtime::{AnyObject, Bool, ClassBuilder, NSObject};
use objc2::{msg_send, sel, ClassType};
use prw_window::dock::Dock;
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
    assert!(heard.try_recv().is_ok(), "the click is sent to the window");
}
