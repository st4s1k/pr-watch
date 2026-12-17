use proptest::prelude::*;
use prw_ui::memory::Memory;
use prw_ui::parts::time_tail;
use prw_ui::procs::Procs;
use testkit::Texts;

fn notes() -> BoxedStrategy<String> {
    Texts::new()
        .pieces(&[
            "Mon",
            "Tue",
            "today",
            "yesterday",
            "12:30",
            "5 Dec",
            "17 Sept",
            "(",
            ")",
            ".",
            "`",
        ])
        .samples(&[
            "Queued, last 14:41",
            "Waiting since Mon 12:30",
            "Ready 17 Dec (today)",
            "Checked `cargo test` at 09:05",
            "Pushed \u{e9}\u{2014} Fri 3 Sep",
        ])
        .strategy()
}

proptest! {
    #[test]
    fn a_time_at_the_end_of_a_note_is_found_at_a_letter_edge(text in notes()) {
        if let Some(at) = time_tail(&text) {
            prop_assert!(text.is_char_boundary(at));
        }
    }

    #[test]
    fn a_process_list_is_read_without_stopping(
        text in Texts::new()
            .pieces(&["  PID  %CPU    RSS UCOMM ARGS\n", "123", "  1.5", "  4096 ", "/bin/x", "cargo", "rustc", "--manifest-path=/a/b/Cargo.toml"])
            .samples(&[
                "14820   2.0  50000 cargo            /Users/x/.rustup/bin/cargo test --manifest-path=/Users/x/Workspace/pr-watch-work.noindex/fix-b/Cargo.toml\n",
                " 6905   0.0  79952 Usage for Claude /Applications/Usage for Claude.app/Contents/MacOS/Usage for Claude\n",
                "94024  22.2 739744 2.1.330          claude --settings /x.json\n",
            ])
            .strategy()
    ) {
        let procs = Procs::parse(&text, |name| name == "claude");
        let _ = procs.cpu();
        let _ = procs.by_cpu(3);
        let _ = procs.rest_by_cpu(3);
        let _ = procs.by_memory(3);
        let _ = procs.ours();
        let _ = procs.rss_of("cargo");
    }

    #[test]
    fn the_memory_and_swap_texts_are_read_without_stopping(
        vm in Texts::new().pieces(&["Anonymous pages: 1.\n", "Pages purgeable: 1.\n", "Pages wired down: 1.\n", "Pages occupied by compressor: 1.\n", "page size of ", "16384", ".", "bytes"]).samples(&["Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free:      100.\nAnonymous pages: 200.\nPages purgeable: 20.\nPages wired down: 30.\nPages occupied by compressor: 40.\n"]).strategy(),
        sysctl in Texts::new().pieces(&["vm.swapusage", ": ", "total = ", "used = ", "M", "  "]).samples(&["hw.memsize: 17179869184\nvm.swapusage: total = 2048.00M  used = 1024.50M  free = 1023.50M  (encrypted)\n"]).strategy()
    ) {
        let _ = Memory::parse(&vm, &sysctl);
    }
}
