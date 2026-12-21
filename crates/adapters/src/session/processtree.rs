#[cfg(windows)]
use windows_sys::Win32::Foundation::HANDLE;

#[cfg(windows)]
pub(crate) struct ProcessTree {
    job: HANDLE,
}

#[cfg(windows)]
unsafe impl Send for ProcessTree {}

#[cfg(windows)]
unsafe impl Sync for ProcessTree {}

#[cfg(not(windows))]
pub(crate) struct ProcessTree;

impl ProcessTree {
    pub(crate) fn attach(pid: u32) -> Option<Self> {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::CloseHandle;
            use windows_sys::Win32::System::JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
                SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            };
            use windows_sys::Win32::System::Threading::{
                OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
            };

            let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if job.is_null() {
                return None;
            }
            let tree = Self { job };
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let len = u32::try_from(std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>())
                .unwrap_or(u32::MAX);
            let configured = unsafe {
                SetInformationJobObject(
                    tree.job,
                    JobObjectExtendedLimitInformation,
                    std::ptr::from_ref(&info).cast(),
                    len,
                )
            };
            if configured == 0 {
                return None;
            }
            let process = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
            if process.is_null() {
                return None;
            }
            let assigned = unsafe { AssignProcessToJobObject(tree.job, process) };
            unsafe {
                CloseHandle(process);
            }
            if assigned == 0 {
                return None;
            }
            Some(tree)
        }
        #[cfg(not(windows))]
        {
            let _ = pid;
            None
        }
    }

    pub(crate) fn terminate(tree: Option<&Self>) {
        #[cfg(windows)]
        if let Some(tree) = tree {
            unsafe {
                windows_sys::Win32::System::JobObjects::TerminateJobObject(tree.job, 1);
            }
        }
        #[cfg(not(windows))]
        let _ = tree;
    }
}

#[cfg(windows)]
impl Drop for ProcessTree {
    fn drop(&mut self) {
        if !self.job.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.job);
            }
        }
    }
}
