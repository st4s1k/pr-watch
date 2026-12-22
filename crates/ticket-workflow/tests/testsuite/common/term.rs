use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::Path;
use std::sync::{Arc, Mutex};

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use testkit::Sandbox;

use super::{wait, PRW};

pub struct Term {
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    screen: Arc<Mutex<vt100::Parser>>,
    child: Box<dyn Child + Send + Sync>,
}

impl Term {
    pub fn open(s: &Sandbox, args: &[&str]) -> Term {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("a pty");
        let from = s.command(Path::new(PRW));
        let mut command = CommandBuilder::new(PRW);
        command.args(args);
        if let Some(dir) = from.get_current_dir() {
            command.cwd(dir);
        }
        command.env_clear();
        let overrides: std::collections::HashSet<String> = from
            .get_envs()
            .map(|(k, _)| {
                let s = k.to_string_lossy();
                if cfg!(windows) {
                    s.to_ascii_lowercase()
                } else {
                    s.into_owned()
                }
            })
            .collect();
        for (key, value) in std::env::vars_os() {
            let k = key.to_string_lossy();
            let norm = if cfg!(windows) {
                k.to_ascii_lowercase()
            } else {
                k.into_owned()
            };
            if !overrides.contains(&norm) {
                command.env(key, value);
            }
        }
        for (key, value) in from.get_envs() {
            if let Some(value) = value {
                command.env(key, value);
            }
        }
        let child = pair.slave.spawn_command(command).expect("prw attach runs");
        drop(pair.slave);
        let screen = Arc::new(Mutex::new(vt100::Parser::new(nz(24), nz(80), 0)));
        let writer = Arc::new(Mutex::new(pair.master.take_writer().expect("a writer")));
        let reply_writer = Arc::clone(&writer);
        let mut reader = pair.master.try_clone_reader().expect("a reader");
        let drawn = Arc::clone(&screen);
        std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            let mut tail = [0u8; 3];
            let mut tail_len = 0usize;
            while let Ok(n) = reader.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                if cfg!(windows) {
                    let mut buf = Vec::with_capacity(tail_len + n);
                    buf.extend_from_slice(&tail[..tail_len]);
                    buf.extend_from_slice(&chunk[..n]);
                    let mut pos = 0;
                    while let Some(off) = buf[pos..].windows(4).position(|w| w == b"\x1b[6n") {
                        if let Ok(mut out) = reply_writer.lock() {
                            let _ = out.write_all(b"\x1b[1;1R");
                            let _ = out.flush();
                        }
                        pos += off + 4;
                    }
                    let keep = buf.len().saturating_sub(3).max(pos);
                    tail_len = buf.len() - keep;
                    tail[..tail_len].copy_from_slice(&buf[keep..]);
                }
                drawn.lock().unwrap().process(&chunk[..n]);
            }
        });
        Term {
            writer,
            master: pair.master,
            screen,
            child,
        }
    }

    pub fn type_in(&mut self, text: &str) {
        let mut writer = self.writer.lock().unwrap();
        writer.write_all(text.as_bytes()).expect("typing");
        writer.flush().expect("typing");
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        self.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .expect("a resize");
        self.screen.lock().unwrap().set_size(nz(rows), nz(cols));
    }

    pub fn text(&self) -> String {
        self.screen.lock().unwrap().screen().contents()
    }

    pub fn sees(&self, word: &str) -> bool {
        wait(|| self.text().contains(word))
    }

    pub fn ended(&mut self) -> bool {
        self.child.try_wait().is_ok_and(|status| status.is_some())
    }

    pub fn close(mut self) {
        let _ = self.child.kill();
    }
}

fn nz(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).expect("not zero")
}
