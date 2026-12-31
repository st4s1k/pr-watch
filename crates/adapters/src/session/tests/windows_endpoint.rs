#![allow(unsafe_code)]
use std::cell::Cell;
use std::ffi::c_void;

use super::{create_server, free_local, server};

thread_local! {
    static FREES: Cell<usize> = const { Cell::new(0) };
}

unsafe fn counting_free(ptr: *mut c_void) {
    FREES.with(|count| count.set(count.get() + 1));
    unsafe { free_local(ptr) };
}

fn reset_frees() {
    FREES.with(|count| count.set(0));
}

fn frees() -> usize {
    FREES.with(Cell::get)
}

#[test]
fn frees_descriptor_on_success_and_error() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let name = format!(r"\\.\pipe\pr-watch-test-free-{}", std::process::id());
        reset_frees();
        let pipe = create_server(&name, true, counting_free).unwrap();
        assert_eq!(frees(), 1);

        reset_frees();
        let err = create_server(&name, true, counting_free);
        assert!(err.is_err());
        assert_eq!(frees(), 1);

        drop(pipe);
        assert_eq!(frees(), 1);
    });
}

#[test]
fn server_creates_first_pipe_instance() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let name = format!(r"\\.\pipe\pr-watch-test-server-{}", std::process::id());
        let pipe = server(&name, true).expect("first pipe instance");
        let duplicate = server(&name, true);
        assert!(
            duplicate.is_err(),
            "first_pipe_instance(true) must reject a duplicate server"
        );
        drop(pipe);
    });
}
