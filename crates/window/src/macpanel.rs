use block2::RcBlock;
use eframe::egui::{Context, ViewportId};
use objc2::ffi::object_setClass;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSPanel,
    NSPopUpMenuWindowLevel, NSWindow, NSWindowCollectionBehavior, NSWindowLevel, NSWindowStyleMask,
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
            unsafe {
                let () = msg_send![obj, removeObserver: observer, forKeyPath: key_path];
            }
            (observer, key_path, options)
        })
    };
    let raw_isa = AsRef::<AnyObject>::as_ref(obj).class();
    if observation_info(obj).is_null()
        && !raw_isa.name().to_bytes().starts_with(b"NSKVONotifying_")
        && target.instance_size() == raw_isa.instance_size()
    {
        let obj_ptr = std::ptr::from_ref::<NSObject>(obj)
            .cast::<AnyObject>()
            .cast_mut();
        unsafe { object_setClass(obj_ptr, target) };
    }
    if let Some((observer, key_path, options)) = removed {
        let context: *mut c_void = std::ptr::null_mut();
        unsafe {
            let () = msg_send![
                obj,
                addObserver: observer,
                forKeyPath: key_path,
                options: options,
                context: context
            ];
        }
    }
    obj.isKindOfClass(target)
}

fn observation_info(obj: &NSObject) -> *mut c_void {
    unsafe { msg_send![obj, observationInfo] }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalMouseAction {
    Keep,
    StatusPressBegin,
    StatusPressEnd,
    Dismiss,
}

pub fn classify_local_mouse(
    clicked_window: isize,
    panel_window: isize,
    status_window: Option<isize>,
    event_type: NSEventType,
    modifiers: NSEventModifierFlags,
) -> LocalMouseAction {
    if event_type == NSEventType::LeftMouseUp {
        return LocalMouseAction::StatusPressEnd;
    }
    if clicked_window == panel_window {
        return LocalMouseAction::Keep;
    }
    if status_window == Some(clicked_window)
        && event_type == NSEventType::LeftMouseDown
        && !modifiers.contains(NSEventModifierFlags::Control)
    {
        return LocalMouseAction::StatusPressBegin;
    }
    LocalMouseAction::Dismiss
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LivePanelWindow {
    pub number: isize,
    pub configured: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitoredWindows {
    pub panel: isize,
    pub status: Option<isize>,
}

pub trait PanelHost {
    fn window(&self, title: &str, config: MacPanelConfig) -> Option<LivePanelWindow>;
    fn configure(&mut self, title: &str, config: MacPanelConfig) -> bool;
    fn order_front(&mut self, title: &str) -> bool;
    fn install_monitors(
        &mut self,
        ctx: &Context,
        targets: MonitoredWindows,
        dismissed: &Arc<AtomicBool>,
        status_pressing: &Arc<AtomicBool>,
    );
    fn remove_monitors(&mut self);
}

#[derive(Default)]
struct AppKitPanelHost {
    global_monitor: Option<Retained<AnyObject>>,
    local_monitor: Option<Retained<AnyObject>>,
}

impl PanelHost for AppKitPanelHost {
    fn window(&self, title: &str, config: MacPanelConfig) -> Option<LivePanelWindow> {
        let window = find_window(title)?;
        Some(LivePanelWindow {
            number: window.windowNumber(),
            configured: is_window_configured(&window, config),
        })
    }

    fn configure(&mut self, title: &str, config: MacPanelConfig) -> bool {
        let Some(window) = find_window(title) else {
            return false;
        };
        apply_config(&window, config);
        is_window_configured(&window, config)
    }

    fn order_front(&mut self, title: &str) -> bool {
        let Some(window) = find_window(title) else {
            return false;
        };
        window.orderFrontRegardless();
        true
    }

    fn install_monitors(
        &mut self,
        ctx: &Context,
        targets: MonitoredWindows,
        dismissed: &Arc<AtomicBool>,
        status_pressing: &Arc<AtomicBool>,
    ) {
        self.remove_monitors();
        let global_mask =
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
        let local_mask = global_mask | NSEventMask::LeftMouseUp;

        let dismissed_global = Arc::clone(dismissed);
        let status_pressing_global = Arc::clone(status_pressing);
        let wake_global = ctx.clone();
        let global_block = RcBlock::new(move |_event: NonNull<NSEvent>| {
            status_pressing_global.store(false, Ordering::Release);
            dismissed_global.store(true, Ordering::Release);
            wake_global.request_repaint_of(ViewportId::ROOT);
        });
        self.global_monitor =
            NSEvent::addGlobalMonitorForEventsMatchingMask_handler(global_mask, &global_block);

        let dismissed_local = Arc::clone(dismissed);
        let status_pressing_local = Arc::clone(status_pressing);
        let wake_local = ctx.clone();
        let local_block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            let event_ref = unsafe { event.as_ref() };
            match classify_local_mouse(
                event_ref.windowNumber(),
                targets.panel,
                targets.status,
                event_ref.r#type(),
                event_ref.modifierFlags(),
            ) {
                LocalMouseAction::Keep => {}
                LocalMouseAction::StatusPressBegin => {
                    status_pressing_local.store(true, Ordering::Release);
                }
                LocalMouseAction::StatusPressEnd => {
                    status_pressing_local.store(false, Ordering::Release);
                }
                LocalMouseAction::Dismiss => {
                    status_pressing_local.store(false, Ordering::Release);
                    dismissed_local.store(true, Ordering::Release);
                    wake_local.request_repaint_of(ViewportId::ROOT);
                }
            }
            event.as_ptr()
        });
        self.local_monitor = unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(local_mask, &local_block)
        };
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

impl Drop for AppKitPanelHost {
    fn drop(&mut self) {
        self.remove_monitors();
    }
}

pub struct MacPanel {
    title: &'static str,
    config: MacPanelConfig,
    needs_order_front: bool,
    unconfigurable_window: Option<isize>,
    status_window: Option<isize>,
    monitored: Option<MonitoredWindows>,
    dismissed: Arc<AtomicBool>,
    status_pressing: Arc<AtomicBool>,
    host: Box<dyn PanelHost>,
}

impl MacPanel {
    pub fn new(title: &'static str) -> Self {
        Self::with_host(title, Box::new(AppKitPanelHost::default()))
    }

    pub fn with_host(title: &'static str, host: Box<dyn PanelHost>) -> Self {
        Self {
            title,
            config: MacPanelConfig::overlay(),
            needs_order_front: false,
            unconfigurable_window: None,
            status_window: None,
            monitored: None,
            dismissed: Arc::new(AtomicBool::new(false)),
            status_pressing: Arc::new(AtomicBool::new(false)),
            host,
        }
    }

    pub fn config(&self) -> MacPanelConfig {
        self.config
    }

    pub fn set_status_window(&mut self, window: Option<isize>) {
        self.status_window = window;
    }

    pub fn status_pressing(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.status_pressing)
    }

    pub fn is_active(&self) -> bool {
        self.needs_order_front
            || self.monitored.is_some()
            || self.unconfigurable_window.is_some()
            || self.dismissed.load(Ordering::Acquire)
            || self.status_pressing.load(Ordering::Acquire)
    }

    pub fn open(&mut self, ctx: &Context) {
        self.dismissed.store(false, Ordering::Release);
        self.status_pressing.store(false, Ordering::Release);
        self.needs_order_front = true;
        self.unconfigurable_window = None;
        if let Some(live) = self.host.window(self.title, self.config) {
            self.ensure_configured(live);
            self.ensure_monitors(ctx, live.number);
        }
    }

    pub fn sync_open(&mut self, ctx: &Context) {
        let Some(live) = self.host.window(self.title, self.config) else {
            return;
        };
        if self.ensure_configured(live) {
            self.needs_order_front = true;
        }
        if self.needs_order_front && self.host.order_front(self.title) {
            self.needs_order_front = false;
        }
        self.ensure_monitors(ctx, live.number);
    }

    pub fn take_dismissed(&self) -> bool {
        self.dismissed.swap(false, Ordering::AcqRel)
    }

    pub fn close(&mut self) {
        self.needs_order_front = false;
        self.unconfigurable_window = None;
        self.dismissed.store(false, Ordering::Release);
        self.status_pressing.store(false, Ordering::Release);
        if self.monitored.take().is_some() {
            self.host.remove_monitors();
        }
    }

    fn ensure_configured(&mut self, live: LivePanelWindow) -> bool {
        if live.configured {
            self.unconfigurable_window = None;
            return false;
        }
        if self.unconfigurable_window == Some(live.number) {
            return false;
        }
        if self.host.configure(self.title, self.config) {
            self.unconfigurable_window = None;
        } else {
            self.unconfigurable_window = Some(live.number);
        }
        true
    }

    fn ensure_monitors(&mut self, ctx: &Context, panel: isize) {
        let target = MonitoredWindows {
            panel,
            status: self.status_window,
        };
        if self.monitored != Some(target) {
            self.host
                .install_monitors(ctx, target, &self.dismissed, &self.status_pressing);
            self.monitored = Some(target);
        }
    }
}

impl Drop for MacPanel {
    fn drop(&mut self) {
        if self.monitored.take().is_some() {
            self.host.remove_monitors();
        }
    }
}

fn find_window(title: &str) -> Option<Retained<NSWindow>> {
    let mtm = MainThreadMarker::new()?;
    let app = shared_app(mtm)?;
    app.windows()
        .into_iter()
        .find(|window| window.title().to_string() == title)
}

fn is_window_configured(window: &NSWindow, config: MacPanelConfig) -> bool {
    if !window.isKindOfClass(panel_class()) {
        return false;
    }
    let panel = unsafe { &*std::ptr::from_ref::<NSWindow>(window).cast::<NSPanel>() };
    window.styleMask().contains(config.style_mask)
        && window
            .collectionBehavior()
            .contains(config.collection_behavior)
        && window.level() == config.level
        && window.hidesOnDeactivate() == config.hides_on_deactivate
        && panel.isFloatingPanel() == config.floating_panel
        && panel.worksWhenModal() == config.works_when_modal
        && !panel.becomesKeyOnlyIfNeeded()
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
