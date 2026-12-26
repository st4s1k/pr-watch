use block2::RcBlock;
use eframe::egui::{Context, ViewportId};
use objc2::ffi::object_setClass;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSPanel, NSPopUpMenuWindowLevel, NSWindow,
    NSWindowCollectionBehavior, NSWindowLevel, NSWindowStyleMask,
};
use objc2_foundation::{ns_string, NSString};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

define_class!(
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrwMenuPanel"]
    struct PrwMenuPanel;

    impl PrwMenuPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacPanelConfig {
    pub style_mask: NSWindowStyleMask,
    pub collection_behavior: NSWindowCollectionBehavior,
    pub level: NSWindowLevel,
    pub hides_on_deactivate: bool,
    pub floating_panel: bool,
    pub works_when_modal: bool,
}

impl MacPanelConfig {
    pub fn overlay() -> Self {
        Self {
            style_mask: NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            collection_behavior: NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
            level: NSPopUpMenuWindowLevel,
            hides_on_deactivate: false,
            floating_panel: true,
            works_when_modal: true,
        }
    }
}

pub fn panel_class() -> &'static AnyClass {
    PrwMenuPanel::class()
}

pub fn reclass_preserving_kvo(
    obj: &NSObject,
    target: &AnyClass,
    kvo: Option<(&NSObject, &NSString, usize)>,
) -> bool {
    if obj.isKindOfClass(target) {
        return true;
    }
    let removed = if observation_info(obj).is_null() {
        None
    } else {
        kvo.map(|(observer, key_path, options)| {
            let () = unsafe { msg_send![obj, removeObserver: observer, forKeyPath: key_path] };
            (observer, key_path, options)
        })
    };
    let obj_ptr = std::ptr::from_ref::<NSObject>(obj)
        .cast::<AnyObject>()
        .cast_mut();
    let raw_isa = unsafe { (*obj_ptr).class() };
    if observation_info(obj).is_null()
        && !raw_isa.name().to_bytes().starts_with(b"NSKVONotifying_")
        && target.instance_size() == raw_isa.instance_size()
    {
        unsafe { object_setClass(obj_ptr, target) };
    }
    if let Some((observer, key_path, options)) = removed {
        let context: *mut c_void = std::ptr::null_mut();
        let () = unsafe {
            msg_send![
                obj,
                addObserver: observer,
                forKeyPath: key_path,
                options: options,
                context: context
            ]
        };
    }
    obj.isKindOfClass(target)
}

fn observation_info(obj: &NSObject) -> *mut c_void {
    unsafe { msg_send![obj, observationInfo] }
}

pub struct MacPanel {
    title: &'static str,
    config: MacPanelConfig,
    configured: bool,
    needs_order_front: bool,
    dismissed: Arc<AtomicBool>,
    global_monitor: Option<Retained<AnyObject>>,
    local_monitor: Option<Retained<AnyObject>>,
}

impl MacPanel {
    pub fn new(title: &'static str) -> Self {
        Self {
            title,
            config: MacPanelConfig::overlay(),
            configured: false,
            needs_order_front: false,
            dismissed: Arc::new(AtomicBool::new(false)),
            global_monitor: None,
            local_monitor: None,
        }
    }

    pub fn config(&self) -> MacPanelConfig {
        self.config
    }

    pub fn ensure_configured(&mut self) -> bool {
        if self.configured {
            return true;
        }
        let Some(window) = self.find_window() else {
            return false;
        };
        apply_config(&window, self.config);
        self.configured = true;
        true
    }

    pub fn open(&mut self, ctx: &Context) {
        self.dismissed.store(false, Ordering::Release);
        let _ = self.ensure_configured();
        self.install_monitors(ctx);
        self.needs_order_front = true;
    }

    pub fn order_front_if_needed(&mut self, ctx: &Context) {
        if !self.needs_order_front {
            return;
        }
        let Some(window) = self.find_window() else {
            return;
        };
        apply_config(&window, self.config);
        self.configured = true;
        if self.global_monitor.is_none() {
            self.install_monitors(ctx);
        }
        window.orderFrontRegardless();
        self.needs_order_front = false;
    }

    pub fn take_dismissed(&self) -> bool {
        self.dismissed.swap(false, Ordering::AcqRel)
    }

    pub fn close(&mut self) {
        self.needs_order_front = false;
        self.dismissed.store(false, Ordering::Release);
        self.remove_monitors();
    }

    fn find_window(&self) -> Option<Retained<NSWindow>> {
        let mtm = MainThreadMarker::new()?;
        let app = shared_app(mtm)?;
        app.windows()
            .into_iter()
            .find(|window| window.title().to_string() == self.title)
    }

    fn install_monitors(&mut self, ctx: &Context) {
        self.remove_monitors();
        let Some(window) = self.find_window() else {
            return;
        };
        let panel_number = window.windowNumber();
        let mask =
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;

        let dismissed_global = Arc::clone(&self.dismissed);
        let wake_global = ctx.clone();
        let global_block = RcBlock::new(move |_event: NonNull<NSEvent>| {
            dismissed_global.store(true, Ordering::Release);
            wake_global.request_repaint_of(ViewportId::ROOT);
        });
        self.global_monitor =
            NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global_block);

        let dismissed_local = Arc::clone(&self.dismissed);
        let wake_local = ctx.clone();
        let local_block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            let clicked_window = unsafe { event.as_ref() }.windowNumber();
            if clicked_window != panel_number {
                dismissed_local.store(true, Ordering::Release);
                wake_local.request_repaint_of(ViewportId::ROOT);
            }
            event.as_ptr()
        });
        self.local_monitor =
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local_block) };
    }

    fn remove_monitors(&mut self) {
        if let Some(monitor) = self.global_monitor.take() {
            unsafe { NSEvent::removeMonitor(&monitor) };
        }
        if let Some(monitor) = self.local_monitor.take() {
            unsafe { NSEvent::removeMonitor(&monitor) };
        }
    }
}

impl Drop for MacPanel {
    fn drop(&mut self) {
        self.remove_monitors();
    }
}

fn shared_app(mtm: MainThreadMarker) -> Option<Retained<NSApplication>> {
    extern "C" {
        static NSApp: *mut AnyObject;
    }
    if unsafe { NSApp.is_null() } {
        return None;
    }
    Some(NSApplication::sharedApplication(mtm))
}

fn apply_config(window: &NSWindow, config: MacPanelConfig) {
    let delegate = window.delegate();
    let kvo = delegate
        .as_deref()
        .map(AsRef::<AnyObject>::as_ref)
        .filter(|delegate| delegate.class().name() == c"WinitWindowDelegate")
        .and_then(AnyObject::downcast_ref::<NSObject>)
        .map(|observer| (observer, ns_string!("effectiveAppearance"), 0x03usize));
    if reclass_preserving_kvo(window, panel_class(), kvo) {
        window.setStyleMask(config.style_mask);
        let panel = unsafe { &*std::ptr::from_ref::<NSWindow>(window).cast::<NSPanel>() };
        panel.setFloatingPanel(config.floating_panel);
        panel.setWorksWhenModal(config.works_when_modal);
        panel.setBecomesKeyOnlyIfNeeded(false);
    }
    window.setHidesOnDeactivate(config.hides_on_deactivate);
    window.setCollectionBehavior(config.collection_behavior);
    window.setLevel(config.level);
}
