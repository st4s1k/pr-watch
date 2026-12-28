use crate::presence::Knock;
use eframe::egui::Context;
use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{sel, Encode};
use std::ffi::CString;
use std::sync::mpsc::SyncSender;
use std::sync::OnceLock;

const DELEGATE: &std::ffi::CStr = c"WinitApplicationDelegate";

static CLICKS: OnceLock<(SyncSender<Knock>, Context)> = OnceLock::new();

pub struct Dock;

impl Dock {
    pub fn listen(clicks: SyncSender<Knock>, wake: Context) -> bool {
        type Reopen = extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, Bool) -> Bool;
        type Terminate = extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> usize;
        if CLICKS.set((clicks, wake)).is_err() {
            return false;
        }
        let Some(class) = AnyClass::get(DELEGATE) else {
            return false;
        };
        let Ok(reopen_types) = CString::new(format!("{}@:@{}", Bool::ENCODING, Bool::ENCODING))
        else {
            return false;
        };
        let Ok(terminate_types) = CString::new(format!("{}@:@", usize::ENCODING)) else {
            return false;
        };
        let (reopen, terminate): (Imp, Imp) = unsafe {
            (
                std::mem::transmute::<Reopen, Imp>(reopen),
                std::mem::transmute::<Terminate, Imp>(terminate),
            )
        };
        let class = std::ptr::from_ref::<AnyClass>(class).cast_mut();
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

fn knock(knock: Knock) {
    if let Some((clicks, wake)) = CLICKS.get() {
        if let Err(why) = clicks.try_send(knock) {
            tracing::warn!(%why, "dock knock dropped");
        }
        wake.request_repaint();
    }
}

extern "C-unwind" fn reopen(
    _this: &AnyObject,
    _cmd: Sel,
    _app: &AnyObject,
    _visible: Bool,
) -> Bool {
    knock(Knock::Reopen);
    Bool::YES
}

extern "C-unwind" fn terminate(_this: &AnyObject, _cmd: Sel, _app: &AnyObject) -> usize {
    knock(Knock::CmdQ);
    0
}
