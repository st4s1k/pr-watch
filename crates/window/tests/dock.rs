#![allow(unsafe_code)]
use eframe::egui::Context;
use objc2::runtime::{AnyObject, Bool, ClassBuilder, NSObject};
use objc2::{msg_send, sel, ClassType};
use prw_window::dock::Dock;
use prw_window::presence::Knock;
use std::sync::mpsc::sync_channel;

#[test]
fn a_click_on_the_dock_icon_reaches_the_window_through_the_delegate() {
    let builder = ClassBuilder::new(c"WinitApplicationDelegate", NSObject::class())
        .expect("the stand-in delegate class");
    let class = builder.register();
    let (clicks, heard) = sync_channel(4);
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
    let (clicks, heard) = sync_channel(4);
    assert!(Dock::listen(clicks, Context::default()));
    assert!(class.responds_to(sel!(applicationShouldTerminate:)));
    let delegate: *mut AnyObject = unsafe { msg_send![class, new] };
    let answer: usize = unsafe { msg_send![delegate, applicationShouldTerminate: delegate] };
    assert_eq!(
        answer, 0,
        "NSTerminateCancel: the window's own Quit ends the app"
    );
    assert_eq!(heard.try_recv(), Ok(Knock::CmdQ));
}

#[test]
fn dock_listen_converts_callbacks_without_unsafe_transmute() {
    let source = include_str!("../src/dock.rs");
    assert!(
        !source.contains("transmute"),
        "dock.rs must convert callbacks via MethodImplementation without std::mem::transmute"
    );
    let before_add_method = source
        .split("class_addMethod(")
        .next()
        .expect("dock.rs must call class_addMethod");
    let unsafe_before_add_method: Vec<(usize, &str)> = before_add_method
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains("unsafe {") || line.contains("unsafe fn"))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        unsafe_before_add_method.len() <= 1,
        "dock.rs must not have an unsafe block before class_addMethod, found: {unsafe_before_add_method:?}"
    );
}
