use super::*;

fn raw(words: &[&str]) -> Vec<String> {
    words.iter().copied().map(String::from).collect()
}

#[test]
fn early_info_handles_version_and_wrapped_help_without_state_dir() {
    for tool in [Tool::PrWatch, Tool::TicketWorkflow] {
        let ver = Start(tool)
            .early_info(&raw(&["--version"]))
            .expect("version handled early")
            .expect("version ok");
        assert!(ver.starts_with(&format!("{} ", tool.binary())), "{ver}");

        let help = Start(tool)
            .early_info(&raw(&["--help"]))
            .expect("help handled early")
            .expect("help ok");
        assert!(help.lines().count() > 1, "help should wrap: {help}");
        for line in help.lines() {
            assert!(line.len() <= 80, "line too long ({}): {line}", line.len());
        }
    }
}
