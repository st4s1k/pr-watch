pub struct Handles;

impl Handles {
    pub fn uninherit_std() {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Foundation::{
                SetHandleInformation, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
            };

            let handles = [
                std::io::stdin().as_raw_handle(),
                std::io::stdout().as_raw_handle(),
                std::io::stderr().as_raw_handle(),
            ];
            for handle in handles {
                if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                    unsafe {
                        SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
                    }
                }
            }
        }
    }
}
