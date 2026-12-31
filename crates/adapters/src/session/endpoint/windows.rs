#![allow(unsafe_code)]
use prw_types::statedir::StateDir;
use std::ffi::c_void;
use std::io;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::time::Duration;

use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{LocalFree, ERROR_PIPE_BUSY};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;

use super::{Accept, Duplex, Endpoint};

const YOUR_USER_ONLY: &str = "D:P(A;;GA;;;OW)";
const BUSY_ATTEMPTS: usize = 400;
const BUSY_PAUSE: Duration = Duration::from_millis(5);

pub struct Connector<'a> {
    state: &'a StateDir,
}

impl<'a> Connector<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    fn old_pipe_name(&self, id: &str) -> String {
        let place: String = format!("{}-{id}", self.state.display())
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        format!(r"\\.\pipe\pr-watch-{place}")
    }

    pub async fn connect_async(&self, id: &str) -> io::Result<Box<dyn Duplex>> {
        match Self::open(&Endpoint::new(self.state).pipe_name(id)).await {
            Err(missing) if missing.kind() == io::ErrorKind::NotFound => {
                match Self::open(&self.old_pipe_name(id)).await {
                    Err(why) if !Self::busy(&why) => Err(missing),
                    opened => opened,
                }
            }
            opened => opened,
        }
    }

    fn busy(why: &io::Error) -> bool {
        why.raw_os_error() == i32::try_from(ERROR_PIPE_BUSY).ok()
    }

    async fn open(name: &str) -> io::Result<Box<dyn Duplex>> {
        let mut attempt = 0;
        loop {
            match ClientOptions::new().open(name) {
                Ok(pipe) => return Ok(Box::new(pipe)),
                Err(why) if Self::busy(&why) && attempt < BUSY_ATTEMPTS => {
                    attempt += 1;
                    tokio::time::sleep(BUSY_PAUSE).await;
                }
                Err(why) => return Err(why),
            }
        }
    }
}

pub struct Listener {
    name: String,
    marker: PathBuf,
    next: NamedPipeServer,
}

impl Listener {
    pub fn bind(state_dir: &StateDir, id: &str) -> io::Result<Listener> {
        let endpoint = Endpoint::new(state_dir);
        std::fs::create_dir_all(endpoint.folder())?;
        let name = endpoint.pipe_name(id);
        let next = server(&name, true)?;
        let marker = endpoint.marker(id);
        std::fs::write(&marker, "")?;
        Ok(Listener { name, marker, next })
    }

    pub async fn accept(&mut self) -> io::Result<Box<dyn Duplex>> {
        self.next.connect().await?;
        let ready = std::mem::replace(&mut self.next, server(&self.name, false)?);
        Ok(Box::new(ready))
    }

    pub fn close(&self) {
        Endpoint::remove_if_present(&self.marker);
    }
}

impl Accept for Listener {
    async fn accept(&mut self) -> io::Result<Box<dyn Duplex>> {
        Listener::accept(self).await
    }
}

struct SecurityDescriptor {
    ptr: *mut c_void,
    free: unsafe fn(*mut c_void),
}

impl SecurityDescriptor {
    fn from_sddl(sddl: &str, free: unsafe fn(*mut c_void)) -> io::Result<Self> {
        let wide: Vec<u16> = sddl.encode_utf16().chain(Some(0)).collect();
        let mut ptr: *mut c_void = null_mut();
        let converted = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide.as_ptr(),
                SDDL_REVISION_1,
                &raw mut ptr,
                null_mut(),
            )
        };
        if converted == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { ptr, free })
    }

    fn as_ptr(&self) -> *mut c_void {
        self.ptr
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { (self.free)(self.ptr) };
        }
    }
}

unsafe fn free_local(ptr: *mut c_void) {
    unsafe {
        LocalFree(ptr);
    }
}

fn server(name: &str, first: bool) -> io::Result<NamedPipeServer> {
    create_server(name, first, free_local)
}

fn create_server(
    name: &str,
    first: bool,
    free: unsafe fn(*mut c_void),
) -> io::Result<NamedPipeServer> {
    let descriptor = SecurityDescriptor::from_sddl(YOUR_USER_ONLY, free)?;
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(std::mem::size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(u32::MAX),
        lpSecurityDescriptor: descriptor.as_ptr(),
        bInheritHandle: 0,
    };
    unsafe {
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(name, std::ptr::from_mut(&mut attributes).cast())
    }
}

#[cfg(test)]
#[path = "../tests/windows_endpoint.rs"]
mod tests;
