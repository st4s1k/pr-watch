#![allow(unsafe_code)]
use std::collections::HashMap;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Wdk::System::Threading::{
    NtQueryInformationProcess, ProcessCommandLineInformation,
};
use windows_sys::Win32::Foundation::{FILETIME, INVALID_HANDLE_VALUE, UNICODE_STRING};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::processes::{Process, Processes};

pub(crate) struct ProcessSnapshot(Vec<Listed>);

struct Listed {
    pid: u32,
    ppid: u32,
    file: String,
}

struct Opened(OwnedHandle);

impl Opened {
    fn of(pid: u32) -> Option<Self> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!handle.is_null()).then(|| Self(unsafe { OwnedHandle::from_raw_handle(handle) }))
    }

    fn started(&self) -> Option<u64> {
        let mut started = FILETIME::default();
        let mut rest = [FILETIME::default(); 3];
        let [ended, kernel, user] = &mut rest;
        let got = unsafe {
            GetProcessTimes(
                self.0.as_raw_handle(),
                &raw mut started,
                ended,
                kernel,
                user,
            )
        };
        (got != 0)
            .then(|| (u64::from(started.dwHighDateTime) << 32) | u64::from(started.dwLowDateTime))
    }

    fn command_line(&self) -> Option<String> {
        let mut size = 0;
        unsafe {
            NtQueryInformationProcess(
                self.0.as_raw_handle(),
                ProcessCommandLineInformation,
                std::ptr::null_mut(),
                0,
                &raw mut size,
            )
        };
        let bytes = usize::try_from(size).ok()?;
        if bytes < std::mem::size_of::<UNICODE_STRING>() {
            return None;
        }
        let mut answer = vec![0u64; bytes.div_ceil(8)];
        let status = unsafe {
            NtQueryInformationProcess(
                self.0.as_raw_handle(),
                ProcessCommandLineInformation,
                answer.as_mut_ptr().cast(),
                size,
                &raw mut size,
            )
        };
        if status < 0 {
            return None;
        }
        let text = unsafe { answer.as_ptr().cast::<UNICODE_STRING>().read() };
        if text.Buffer.is_null() {
            return None;
        }
        let units =
            unsafe { std::slice::from_raw_parts(text.Buffer, usize::from(text.Length) / 2) };
        Some(String::from_utf16_lossy(units))
    }
}

impl ProcessSnapshot {
    pub fn processes(&self) -> Processes {
        let opened: HashMap<u32, Opened> = self
            .0
            .iter()
            .filter_map(|one| Some((one.pid, Opened::of(one.pid)?)))
            .collect();
        let started = |pid: u32| opened.get(&pid).and_then(Opened::started);
        let is_parent = |one: &Listed| match (started(one.ppid), started(one.pid)) {
            (Some(parent), Some(child)) => parent <= child,
            _ => true,
        };
        let all = self
            .0
            .iter()
            .map(|one| {
                let line = opened.get(&one.pid).and_then(Opened::command_line);
                Process {
                    pid: one.pid,
                    ppid: if is_parent(one) { one.ppid } else { 0 },
                    command: Process::command_on_windows(&one.file, &line.unwrap_or_default()),
                }
            })
            .collect();
        Processes(all)
    }

    pub fn take() -> io::Result<Self> {
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
        let mut entry = PROCESSENTRY32W {
            dwSize: u32::try_from(std::mem::size_of::<PROCESSENTRY32W>())
                .map_err(io::Error::other)?,
            ..Default::default()
        };
        let mut all = Vec::new();
        let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &raw mut entry) } != 0;
        while more {
            let end = entry
                .szExeFile
                .iter()
                .position(|unit| *unit == 0)
                .unwrap_or(entry.szExeFile.len());
            all.push(Listed {
                pid: entry.th32ProcessID,
                ppid: entry.th32ParentProcessID,
                file: String::from_utf16_lossy(&entry.szExeFile[..end]),
            });
            more = unsafe { Process32NextW(snapshot.as_raw_handle(), &raw mut entry) } != 0;
        }
        Ok(Self(all))
    }
}
