//! A named pipe for your user only, with a marker file beside it so the sessions can be listed.
use std::ffi::c_void;
use std::fs::{File as Stream, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;

use super::{folder, marker, Duplex};

/// Full control for the pipe's owner and nobody else, no inheritance.
const YOUR_USER_ONLY: &str = "D:P(A;;GA;;;OW)";

/// `\\.\pipe\pr-watch-<state folder>-<id>`: a pipe's name has no backslash after the prefix.
fn pipe_name(state_dir: &Path, id: &str) -> String {
    let place: String = format!("{}-{id}", state_dir.display())
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    format!(r"\\.\pipe\pr-watch-{place}")
}

pub fn connect(state_dir: &Path, id: &str) -> io::Result<Stream> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_name(state_dir, id))
}

pub async fn connect_async(state_dir: &Path, id: &str) -> io::Result<Box<dyn Duplex>> {
    Ok(Box::new(
        ClientOptions::new().open(pipe_name(state_dir, id))?,
    ))
}

pub struct Listener {
    name: String,
    marker: PathBuf,
    next: NamedPipeServer,
}

impl Listener {
    pub fn bind(state_dir: &Path, id: &str) -> io::Result<Listener> {
        std::fs::create_dir_all(folder(state_dir))?;
        let name = pipe_name(state_dir, id);
        let next = server(&name, true)?;
        let marker = marker(state_dir, id);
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

/// One instance of the pipe, closed to other computers and to other users.
fn server(name: &str, first: bool) -> io::Result<NamedPipeServer> {
    let sddl: Vec<u16> = YOUR_USER_ONLY.encode_utf16().chain(Some(0)).collect();
    let mut descriptor: *mut c_void = null_mut();
    // SAFETY: `sddl` is a NUL-ended string, `descriptor` receives a descriptor that lives as long as the process.
    let converted = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        )
    };
    if converted == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    // SAFETY: `attributes` points at a valid descriptor and outlives the call.
    unsafe {
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(
                name,
                (&mut attributes as *mut SECURITY_ATTRIBUTES).cast(),
            )
    }
}
