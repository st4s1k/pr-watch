use prw_types::statedir::StateDir;
use std::ffi::c_void;
use std::io;
use std::path::PathBuf;
use std::ptr::null_mut;

use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;

use super::{Accept, Duplex, Endpoint};

const YOUR_USER_ONLY: &str = "D:P(A;;GA;;;OW)";

pub struct Connector<'a> {
    state: &'a StateDir,
}

impl<'a> Connector<'a> {
    pub fn new(state: &'a StateDir) -> Self {
        Self { state }
    }

    fn pipe_name(&self, id: &str) -> String {
        let place: String = format!("{}-{id}", self.state.display())
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        format!(r"\\.\pipe\pr-watch-{place}")
    }

    pub fn connect_async(&self, id: &str) -> std::future::Ready<io::Result<Box<dyn Duplex>>> {
        std::future::ready(ClientOptions::new().open(self.pipe_name(id)).map(|pipe| {
            let duplex: Box<dyn Duplex> = Box::new(pipe);
            duplex
        }))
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
        let name = Connector::new(state_dir).pipe_name(id);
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
        let _ = std::fs::remove_file(&self.marker);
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
