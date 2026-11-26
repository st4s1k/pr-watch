pub struct NoWindow;

impl NoWindow {
    pub const WORDS: [&str; 8] = [
        "run", "progress", "settle", "worker", "topics", "help", "--help", "-h",
    ];

    #[cfg(target_os = "macos")]
    pub fn stay_out_of_the_dock() {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
        if let Some(main) = MainThreadMarker::new() {
            NSApplication::sharedApplication(main)
                .setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn stay_out_of_the_dock() {}
}
