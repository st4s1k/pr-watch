// A click on the Dock icon of a running app that has no window open: macOS asks the app's delegate
// `applicationShouldHandleReopen:hasVisibleWindows:`. winit's delegate does not answer it, so this adds the method to winit's
// delegate class once, before the first window event, and sends each such click to the window (`Presence`), which shows itself
// again, as the Swift app's `applicationShouldHandleReopen` did. It must run on the main thread with the event loop made,
// which is where `eframe` makes the app.
use eframe::egui::Context;
use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{sel, Encode};
use std::ffi::CString;
use std::sync::mpsc::Sender;
use std::sync::OnceLock;

/// The class of winit's application delegate, as winit names it.
const DELEGATE: &std::ffi::CStr = c"WinitApplicationDelegate";

/// Where a click on the Dock icon goes, and the window to wake.
static CLICKS: OnceLock<(Sender<()>, Context)> = OnceLock::new();

/// The Dock icon.
pub struct Dock;

impl Dock {
    /// Sends each click on the Dock icon to `clicks` and wakes `wake`. Gives whether the delegate took the method.
    pub fn listen(clicks: Sender<()>, wake: Context) -> bool {
        if CLICKS.set((clicks, wake)).is_err() {
            return false; // listening already
        }
        let Some(class) = AnyClass::get(DELEGATE) else {
            return false;
        };
        let types = CString::new(format!("{}@:@{}", Bool::ENCODING, Bool::ENCODING))
            .expect("an encoding has no zero byte");
        let method: extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, Bool) -> Bool = reopen;
        // SAFETY: `reopen` takes (self, _cmd, sender, hasVisibleWindows) and returns a BOOL, as `types` says; the class is
        // winit's delegate, which has no such method yet, so nothing is replaced.
        let imp: Imp = unsafe { std::mem::transmute(method) };
        let added = unsafe {
            class_addMethod(
                class as *const AnyClass as *mut AnyClass,
                sel!(applicationShouldHandleReopen:hasVisibleWindows:),
                imp,
                types.as_ptr(),
            )
        };
        added.as_bool()
    }
}

/// The delegate's answer: the click is sent on, and macOS may go on with its own reopen.
extern "C-unwind" fn reopen(
    _this: &AnyObject,
    _cmd: Sel,
    _app: &AnyObject,
    _visible: Bool,
) -> Bool {
    if let Some((clicks, wake)) = CLICKS.get() {
        let _ = clicks.send(());
        wake.request_repaint();
    }
    Bool::YES
}
