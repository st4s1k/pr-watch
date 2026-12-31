#![allow(unsafe_code)]
use std::ffi::c_int;

unsafe extern "C" {
    fn responsibility_get_pid_responsible_for_pid(pid: c_int) -> c_int;
}

pub(crate) struct Responsible;

impl Responsible {
    pub(crate) fn of(pid: u32) -> Option<u32> {
        let Ok(pid) = c_int::try_from(pid) else {
            return None;
        };
        let found = unsafe { responsibility_get_pid_responsible_for_pid(pid) };
        match u32::try_from(found) {
            Ok(found) if found > 0 => Some(found),
            Ok(_) | Err(_) => None,
        }
    }
}
