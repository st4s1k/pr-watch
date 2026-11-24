// What macOS asks of a running app through its delegate, which winit's does not answer. A click on the Dock icon, or a launch,
// of an app with no window open: `applicationShouldHandleReopen:hasVisibleWindows:`; the window (`Presence`) shows itself
// again, as the Swift app's did. Cmd-Q and Quit in the app menu: `applicationShouldTerminate:`, which winit leaves to AppKit's
// own exit that skips the app's Quit (the watcher and `prw serve` kept running); the answer is Cancel and the window runs its
// own Quit, which ends the app when everything is stopped. This adds both methods to winit's delegate class once, before the
// first window event. It must run on the main thread with the event loop made,
// which is where `eframe` makes the app.
use crate::presence::Knock;
use eframe::egui::Context;
use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{sel, Encode};
use std::ffi::CString;
use std::sync::mpsc::Sender;
use std::sync::OnceLock;

/// The class of winit's application delegate, as winit names it.
const DELEGATE: &std::ffi::CStr = c"WinitApplicationDelegate";

/// Where the knocks go, and the window to wake.
static CLICKS: OnceLock<(Sender<Knock>, Context)> = OnceLock::new();

/// The Dock icon.
pub struct Dock;

impl Dock {
    /// Sends each knock (a Dock click or launch, Cmd-Q) to `clicks` and wakes `wake`. Gives whether the delegate took both methods.
    pub fn listen(clicks: Sender<Knock>, wake: Context) -> bool {
        if CLICKS.set((clicks, wake)).is_err() {
            return false; // listening already
        }
        let Some(class) = AnyClass::get(DELEGATE) else {
            return false;
        };
        let reopen_types = CString::new(format!("{}@:@{}", Bool::ENCODING, Bool::ENCODING))
            .expect("an encoding has no zero byte");
        let terminate_types =
            CString::new(format!("{}@:@", usize::ENCODING)).expect("an encoding has no zero byte");
        type Reopen = extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, Bool) -> Bool;
        type Terminate = extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> usize;
        // SAFETY: each function takes what its `types` say, a BOOL or an NSUInteger back; the class is winit's delegate, which
        // has neither method, so nothing is replaced.
        let (reopen, terminate): (Imp, Imp) = unsafe {
            (
                std::mem::transmute::<Reopen, Imp>(reopen),
                std::mem::transmute::<Terminate, Imp>(terminate),
            )
        };
        let class = class as *const AnyClass as *mut AnyClass;
        unsafe {
            class_addMethod(
                class,
                sel!(applicationShouldHandleReopen:hasVisibleWindows:),
                reopen,
                reopen_types.as_ptr(),
            )
            .as_bool()
                && class_addMethod(
                    class,
                    sel!(applicationShouldTerminate:),
                    terminate,
                    terminate_types.as_ptr(),
                )
                .as_bool()
        }
    }
}

/// Sends a knock to the window.
fn knock(knock: Knock) {
    if let Some((clicks, wake)) = CLICKS.get() {
        let _ = clicks.send(knock);
        wake.request_repaint();
    }
}

/// The delegate's answer to a Dock click or a launch: the window shows, and macOS may go on with its own reopen.
extern "C-unwind" fn reopen(
    _this: &AnyObject,
    _cmd: Sel,
    _app: &AnyObject,
    _visible: Bool,
) -> Bool {
    knock(Knock::Reopen);
    Bool::YES
}

/// The delegate's answer to Cmd-Q: not now (NSTerminateCancel). The window runs its Quit, which ends the app.
extern "C-unwind" fn terminate(_this: &AnyObject, _cmd: Sel, _app: &AnyObject) -> usize {
    knock(Knock::Quit);
    0
}
