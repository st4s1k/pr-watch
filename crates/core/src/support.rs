pub struct SupportBundle;

impl SupportBundle {
    pub const NOTE: &str = "It holds the logs, the errors and the settings, with tokens and known names masked. Read it before you share it: names it cannot know may be left.";

    pub fn hover() -> String {
        format!(
            "One zip, shown in {}. {}",
            prw_types::System::current().file_manager(),
            Self::NOTE
        )
    }

    pub fn saved_line(name: &str, shown: bool) -> String {
        let tail = if shown { ", shown" } else { "" };
        format!(
            "Support bundle saved on the computer: {name}{tail}. {}",
            Self::NOTE
        )
    }
}
