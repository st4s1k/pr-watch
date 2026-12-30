#![forbid(unsafe_code)]

pub struct Handles;

impl Handles {
    pub fn uninherit_std() {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsHandle;

            let stdin = std::io::stdin();
            let stdout = std::io::stdout();
            let stderr = std::io::stderr();
            for handle in [stdin.as_handle(), stdout.as_handle(), stderr.as_handle()] {
                Self::uninherit(handle);
            }
        }
    }

    #[cfg(windows)]
    fn uninherit(handle: std::os::windows::io::BorrowedHandle<'_>) {
        use std::os::windows::io::AsRawHandle;
        use win_handles_sys::{set_handle_information, HandleFlags};
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;

        let raw = handle.as_raw_handle();
        if !raw.is_null() && raw != INVALID_HANDLE_VALUE {
            if let Err(why) =
                set_handle_information(handle, HandleFlags::INHERIT, HandleFlags::NONE)
            {
                tracing::debug!(%why, "could not clear inherit flag on std handle");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/handles.rs"]
mod tests;
