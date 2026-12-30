#[cfg(target_os = "linux")]
use std::fs;

use prw_processes::{Ancestors, HostCommand, Processes};

use crate::processlist::ProcessList;

const AGENT_PROGRAMS: [&str; 2] = ["claude", "agy"];
const NODE_RUNNERS: [&str; 4] = ["node", "nodejs", "bun", "deno"];

#[cfg(any(target_os = "macos", target_os = "linux", all(test, unix)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KernelRead {
    Agent,
    Benign,
    Missing,
    Unreadable,
}

#[cfg(any(target_os = "macos", all(test, unix)))]
pub(crate) enum PathRead {
    Found(String),
    Missing,
    Unreadable,
}

pub(crate) struct AgentAncestor;

impl AgentAncestor {
    pub(crate) fn current() -> bool {
        let own = std::process::id();
        let own_ancestors = Ancestors::of(own);
        let peers = Ancestors::peer_pids(own);
        let processes = match ProcessList::read_system() {
            Ok(processes) => Some(processes),
            Err(why) => {
                tracing::debug!(error = %why, "process list failed during agent ancestor check");
                None
            }
        };
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            Self::check_with(
                own,
                &own_ancestors,
                &peers,
                Ancestors::of,
                processes,
                Self::read_kernel_process,
            )
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            if own > 1 && own_ancestors.is_empty() {
                return true;
            }
            let Some(processes) = processes else {
                return true;
            };
            Self::check_with_processes(own, &own_ancestors, &peers, Ancestors::of, &processes)
        }
    }

    #[cfg(any(target_os = "macos", target_os = "linux", all(test, unix)))]
    pub(crate) fn check_with(
        own: u32,
        own_ancestors: &[u32],
        peers: &[u32],
        peer_ancestors: impl Fn(u32) -> Vec<u32>,
        processes: Option<Processes>,
        mut read_kernel: impl FnMut(u32) -> KernelRead,
    ) -> bool {
        if own > 1 && own_ancestors.is_empty() {
            return true;
        }
        match processes {
            Some(processes) => {
                Self::check_with_processes(own, own_ancestors, peers, peer_ancestors, &processes)
            }
            None => Self::fallback(own_ancestors, peers, peer_ancestors, &mut read_kernel),
        }
    }

    fn check_with_processes(
        own: u32,
        own_ancestors: &[u32],
        peers: &[u32],
        peer_ancestors: impl Fn(u32) -> Vec<u32>,
        processes: &Processes,
    ) -> bool {
        let mut all_ancestors = own_ancestors.to_vec();
        for &peer in peers {
            if peer == 0 || peer == own {
                continue;
            }
            for ancestor in peer_ancestors(peer) {
                if !all_ancestors.contains(&ancestor) {
                    all_ancestors.push(ancestor);
                }
            }
        }
        Self::has_for(&all_ancestors, peers, own, processes)
    }

    pub(crate) fn has_for(
        ancestors: &[u32],
        peers: &[u32],
        pid: u32,
        processes: &Processes,
    ) -> bool {
        let mut candidates: Vec<u32> = ancestors
            .iter()
            .copied()
            .chain(processes.ancestors(pid))
            .collect();
        for &peer in peers {
            if peer > 0 && peer != pid {
                candidates.push(peer);
                candidates.extend(processes.ancestors(peer));
            }
        }
        candidates
            .into_iter()
            .filter_map(|candidate| processes.0.iter().find(|one| one.pid == candidate))
            .any(|process| Self::is_agent_process(&process.command))
    }

    #[cfg(any(target_os = "macos", target_os = "linux", all(test, unix)))]
    fn fallback(
        own_ancestors: &[u32],
        peers: &[u32],
        peer_ancestors: impl Fn(u32) -> Vec<u32>,
        read_kernel: &mut impl FnMut(u32) -> KernelRead,
    ) -> bool {
        let mut checked = Vec::new();
        for &pid in own_ancestors {
            if checked.contains(&pid) {
                continue;
            }
            checked.push(pid);
            if read_kernel(pid) != KernelRead::Benign {
                return true;
            }
        }
        for &peer in peers {
            if peer == 0 {
                continue;
            }
            if !checked.contains(&peer) {
                checked.push(peer);
                match read_kernel(peer) {
                    KernelRead::Benign => {}
                    KernelRead::Missing => continue,
                    KernelRead::Agent | KernelRead::Unreadable => return true,
                }
            }
            for ancestor in peer_ancestors(peer) {
                if checked.contains(&ancestor) {
                    continue;
                }
                checked.push(ancestor);
                if read_kernel(ancestor) != KernelRead::Benign {
                    return true;
                }
            }
        }
        false
    }

    #[cfg(target_os = "macos")]
    fn read_kernel_process(pid: u32) -> KernelRead {
        let path = Self::macos_proc_pidpath(pid);
        let cmdline = Self::macos_kern_procargs2(pid);
        Self::classify_macos_process(path, cmdline.as_deref())
    }

    #[cfg(any(target_os = "macos", all(test, unix)))]
    pub(crate) fn classify_macos_process(path: PathRead, cmdline: Option<&str>) -> KernelRead {
        if cmdline.is_some_and(Self::is_agent_process) {
            return KernelRead::Agent;
        }
        match path {
            PathRead::Found(path) => {
                if Self::is_agent_process(&path) {
                    KernelRead::Agent
                } else if Self::is_node_runner_command(&path) && cmdline.is_none() {
                    KernelRead::Unreadable
                } else {
                    KernelRead::Benign
                }
            }
            PathRead::Missing => KernelRead::Missing,
            PathRead::Unreadable => KernelRead::Unreadable,
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn macos_proc_pidpath(pid: u32) -> PathRead {
        let Ok(pid_c) = libc::c_int::try_from(pid) else {
            return PathRead::Unreadable;
        };
        let Ok(max_len) = usize::try_from(libc::PROC_PIDPATHINFO_MAXSIZE) else {
            return PathRead::Unreadable;
        };
        let Ok(buf_size) = u32::try_from(max_len) else {
            return PathRead::Unreadable;
        };
        let mut buf = vec![0u8; max_len];
        let len = unsafe { libc::proc_pidpath(pid_c, buf.as_mut_ptr().cast(), buf_size) };
        if len <= 0 {
            let missing = std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
            return if missing {
                PathRead::Missing
            } else {
                PathRead::Unreadable
            };
        }
        let Ok(len) = usize::try_from(len) else {
            return PathRead::Unreadable;
        };
        let text = String::from_utf8_lossy(&buf[..len.min(buf.len())]).into_owned();
        if text.is_empty() {
            PathRead::Unreadable
        } else {
            PathRead::Found(text)
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn macos_kern_procargs2(pid: u32) -> Option<String> {
        let Ok(pid_c) = libc::c_int::try_from(pid) else {
            return None;
        };
        let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid_c];
        let mut size: libc::size_t = 0;
        let query = unsafe {
            libc::sysctl(
                mib.as_mut_ptr(),
                3,
                std::ptr::null_mut(),
                &raw mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if query != 0 || size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size];
        let read = unsafe {
            libc::sysctl(
                mib.as_mut_ptr(),
                3,
                buf.as_mut_ptr().cast(),
                &raw mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if read != 0 || size == 0 {
            return None;
        }
        Self::parse_kern_procargs2(&buf[..size.min(buf.len())])
    }

    #[cfg(any(target_os = "macos", all(test, unix)))]
    pub(crate) fn parse_kern_procargs2(bytes: &[u8]) -> Option<String> {
        let head = bytes.get(..4)?;
        let Ok(argc_bytes) = <[u8; 4]>::try_from(head) else {
            return None;
        };
        let Ok(argc) = usize::try_from(i32::from_ne_bytes(argc_bytes)) else {
            return None;
        };
        let rest = &bytes[4..];
        let nul = rest.iter().position(|byte| *byte == 0)?;
        let mut cursor = nul;
        while rest.get(cursor) == Some(&0) {
            cursor += 1;
        }
        let mut args = Vec::with_capacity(argc.min(64));
        for _ in 0..argc {
            let slice = rest.get(cursor..)?;
            let end = slice.iter().position(|byte| *byte == 0)?;
            let part = String::from_utf8_lossy(&slice[..end]);
            if !part.is_empty() {
                args.push(Self::quote_arg_if_spaced(&part));
            }
            cursor += end + 1;
        }
        (!args.is_empty()).then(|| args.join(" "))
    }

    #[cfg(any(target_os = "macos", target_os = "linux", all(test, unix)))]
    fn quote_arg_if_spaced(arg: &str) -> String {
        if !arg.contains(char::is_whitespace) {
            return arg.to_string();
        }
        if !arg.contains('"') {
            format!("\"{arg}\"")
        } else if !arg.contains('\'') {
            format!("'{arg}'")
        } else {
            arg.to_string()
        }
    }

    #[cfg(target_os = "linux")]
    fn read_kernel_process(pid: u32) -> KernelRead {
        let exe = match fs::read_link(format!("/proc/{pid}/exe")) {
            Ok(path) => Some(path.to_string_lossy().into_owned()),
            Err(why) => {
                tracing::debug!(pid, error = %why, "proc exe read failed");
                None
            }
        };
        if exe.as_deref().is_some_and(Self::is_agent_process) {
            return KernelRead::Agent;
        }
        match fs::read(format!("/proc/{pid}/cmdline")) {
            Ok(bytes) => {
                let command = bytes
                    .split(|byte| *byte == 0)
                    .filter(|part| !part.is_empty())
                    .map(|part| Self::quote_arg_if_spaced(&String::from_utf8_lossy(part)))
                    .collect::<Vec<_>>()
                    .join(" ");
                if command.is_empty() {
                    match exe {
                        Some(path) if !Self::is_node_runner_command(&path) => KernelRead::Benign,
                        _ => KernelRead::Unreadable,
                    }
                } else if Self::is_agent_process(&command) {
                    KernelRead::Agent
                } else {
                    KernelRead::Benign
                }
            }
            Err(why) => {
                tracing::debug!(pid, error = %why, "proc cmdline read failed");
                if why.kind() == std::io::ErrorKind::NotFound {
                    KernelRead::Missing
                } else {
                    KernelRead::Unreadable
                }
            }
        }
    }

    pub(crate) fn is_agent_process(command: &str) -> bool {
        HostCommand::read(command).is_some()
            || AGENT_PROGRAMS
                .iter()
                .any(|name| HostCommand::after_program(command, name).is_some())
            || Self::is_versioned_claude_command(command)
            || Self::is_node_agent_command(command)
    }

    #[cfg(any(target_os = "macos", target_os = "linux", all(test, unix)))]
    fn is_node_runner_command(command: &str) -> bool {
        NODE_RUNNERS
            .iter()
            .any(|runner| HostCommand::after_program(command, runner).is_some())
    }

    fn is_versioned_claude_command(command: &str) -> bool {
        let trimmed = command.trim_start();
        if let Some(quote) = trimmed.chars().next().filter(|c| matches!(c, '"' | '\'')) {
            let Some((program, rest)) = trimmed[quote.len_utf8()..].split_once(quote) else {
                return false;
            };
            let is_whole = rest.is_empty() || rest.starts_with(char::is_whitespace);
            return is_whole && Self::is_versioned_claude_path(program);
        }
        let normalized = trimmed.replace('\\', "/").to_ascii_lowercase();
        for (at, _) in normalized.match_indices("/claude/versions/") {
            let marker_end = at + "/claude/versions/".len();
            let folder = &trimmed[..marker_end];
            let rest = &trimmed[marker_end..];
            let version = rest.split_whitespace().next().unwrap_or("");
            if Self::is_version_executable(version) && HostCommand::is_program_folder(folder) {
                return true;
            }
        }
        if let Some(rest) = normalized.strip_prefix("claude/versions/") {
            let version = rest.split_whitespace().next().unwrap_or("");
            if Self::is_version_executable(version) {
                return true;
            }
        }
        false
    }

    fn is_versioned_claude_path(program: &str) -> bool {
        let normalized = program.replace('\\', "/").to_ascii_lowercase();
        let Some(version) = normalized
            .rsplit_once("/claude/versions/")
            .map(|(_, rest)| rest)
            .or_else(|| normalized.strip_prefix("claude/versions/"))
        else {
            return false;
        };
        Self::is_version_executable(version)
    }

    fn is_version_executable(version: &str) -> bool {
        version
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_digit())
            && !version.contains(['/', '\\'])
    }

    fn is_node_agent_command(command: &str) -> bool {
        let Some(rest) = NODE_RUNNERS
            .iter()
            .find_map(|runner| HostCommand::after_program(command, runner))
        else {
            return false;
        };
        Self::split_command_args(rest)
            .into_iter()
            .any(|arg| Self::is_node_agent_arg(&arg))
    }

    fn split_command_args(rest: &str) -> Vec<String> {
        let mut args = Vec::new();
        let mut current = String::new();
        let mut quote: Option<char> = None;
        let mut had_token = false;
        for ch in rest.chars() {
            match quote {
                Some(active) if ch == active => {
                    quote = None;
                }
                None if matches!(ch, '"' | '\'') => {
                    quote = Some(ch);
                    had_token = true;
                }
                None if ch.is_whitespace() => {
                    if had_token || !current.is_empty() {
                        args.push(std::mem::take(&mut current));
                        had_token = false;
                    }
                }
                _ => {
                    current.push(ch);
                }
            }
        }
        if had_token || !current.is_empty() {
            args.push(current);
        }
        args
    }

    fn is_node_agent_arg(arg: &str) -> bool {
        let lower = arg.to_ascii_lowercase();
        lower.contains("/claude-code/")
            || lower.contains("\\claude-code\\")
            || lower.contains("/antigravity-cli/")
            || lower.contains("\\antigravity-cli\\")
            || AGENT_PROGRAMS
                .iter()
                .any(|name| Self::script_name_is(&lower, name))
    }

    fn script_name_is(script: &str, name: &str) -> bool {
        let file = script.rsplit(['/', '\\']).next().unwrap_or(script);
        let stem = [".exe", ".mjs", ".cjs", ".js"]
            .into_iter()
            .find_map(|ext| file.strip_suffix(ext))
            .unwrap_or(file);
        stem == name
    }
}
