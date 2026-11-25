// The words `prw-dev` takes that open no window (main.rs runs each in its own process: no window). The screen guard
// (cmds/screenguard.rs) reads this same list: a build session may run `prw-dev` only with one of these words first.
// The maintainer, 2026-11-14, "Yes, queue it": a build's bare `prw-dev` showed "prw-dev, Running in Background" in the Dock.

/// The commands that open no window
pub struct NoWindow;

impl NoWindow {
    /// The first words that start no window
    pub const WORDS: [&str; 8] = [
        "run", "progress", "settle", "worker", "topics", "help", "--help", "-h",
    ];

    /// Takes the program out of the Dock and the app switcher before anything else: `prw-dev run <command>` never shows an icon,
    /// whatever a command touches. Not for the window or `prw-dev tray`, which set their own.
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
