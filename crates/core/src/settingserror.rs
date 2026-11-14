//! What finding your own folder of a repo could not do.

/// What finding your own folder of a repo could not do.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("no folder of yours for {name}: none at ~/Workspace/{short}, and none set in the repo's card in Settings › Repos & rules")]
    NoFolder { name: String, short: String },
    #[error("your folder of {name}, {folder}, is gone: set another in the repo's card in Settings › Repos & rules")]
    FolderGone { name: String, folder: String },
}
