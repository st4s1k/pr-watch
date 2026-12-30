#[cfg(unix)]
use super::{AgentAncestor, PathRead};

fn has_unsafe_token(line: &str) -> bool {
    let mut rest = line;
    while let Some(pos) = rest.find("unsafe") {
        let before_ok = pos == 0
            || !rest.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && rest.as_bytes()[pos - 1] != b'_';
        let after = &rest[pos + "unsafe".len()..];
        let after_ok = after
            .as_bytes()
            .first()
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if before_ok && after_ok {
            let trimmed_after = after.trim_start();
            if trimmed_after.starts_with('{')
                || trimmed_after.starts_with("fn ")
                || trimmed_after.starts_with("impl ")
                || trimmed_after.starts_with("trait ")
            {
                return true;
            }
        }
        rest = after;
    }
    false
}

fn fn_block<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("missing {signature}"));
    let tail = &source[start..];
    let body_start = tail.find('\n').map_or(tail.len(), |idx| idx + 1);
    let body_tail = &tail[body_start..];
    let end = ["\n    #[", "\n    fn ", "\n    pub", "\n}"]
        .into_iter()
        .filter_map(|marker| body_tail.find(marker))
        .min()
        .map_or(tail.len(), |offset| body_start + offset);
    &tail[..end]
}

#[test]
fn macos_proc_pidpath_has_no_unsafe_code() {
    let source = include_str!("../agentancestor.rs");
    let block = fn_block(source, "fn macos_proc_pidpath(");
    let hits: Vec<(usize, &str)> = block
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "macos_proc_pidpath must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        !block.contains("libc::proc_pidpath"),
        "macos_proc_pidpath must not call libc::proc_pidpath directly"
    );

    #[cfg(unix)]
    {
        let srch = format!(
            "return code = 0, errno = {}, No such process",
            rustix::io::Errno::SRCH.raw_os_error()
        );
        let perm = format!(
            "return code = 0, errno = {}, Operation not permitted",
            rustix::io::Errno::PERM.raw_os_error()
        );
        assert_eq!(
            AgentAncestor::classify_pidpath_error(&srch),
            PathRead::Missing
        );
        assert_eq!(
            AgentAncestor::classify_pidpath_error(&perm),
            PathRead::Unreadable
        );
        assert_eq!(
            AgentAncestor::classify_pidpath_error(
                "return code = 0, errno = 30, Read-only file system"
            ),
            PathRead::Unreadable
        );
        assert_eq!(
            AgentAncestor::classify_pidpath_error("Invalid UTF-8 sequence"),
            PathRead::Unreadable
        );
    }

    #[cfg(target_os = "macos")]
    {
        assert!(matches!(
            AgentAncestor::macos_proc_pidpath(1),
            PathRead::Found(path) if path.contains("launchd")
        ));
        assert_eq!(
            AgentAncestor::macos_proc_pidpath(u32::MAX),
            PathRead::Unreadable
        );
        assert_eq!(
            AgentAncestor::macos_proc_pidpath(i32::MAX.cast_unsigned()),
            PathRead::Missing
        );
    }
}

#[test]
fn macos_kern_procargs2_has_no_unsafe_sysctl() {
    let source = include_str!("../agentancestor.rs");
    let block = fn_block(source, "fn macos_kern_procargs2(");
    let hits: Vec<(usize, &str)> = block
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "macos_kern_procargs2 must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        !block.contains("libc::sysctl"),
        "macos_kern_procargs2 must not call libc::sysctl directly"
    );

    #[cfg(unix)]
    {
        use std::ffi::OsString;

        assert_eq!(AgentAncestor::format_macos_cmdline(&[]), None);
        assert_eq!(
            AgentAncestor::format_macos_cmdline(&[OsString::new(), OsString::from("")]),
            None
        );
        assert_eq!(
            AgentAncestor::format_macos_cmdline(&[
                OsString::from("/opt/homebrew/bin/node"),
                OsString::from("/Users/John Doe/node_modules/@anthropic-ai/claude-code/cli.js"),
            ]),
            Some(
                "/opt/homebrew/bin/node \"/Users/John Doe/node_modules/@anthropic-ai/claude-code/cli.js\""
                    .to_string()
            )
        );
    }

    #[cfg(target_os = "macos")]
    {
        assert!(AgentAncestor::macos_kern_procargs2(std::process::id()).is_some());
        assert_eq!(AgentAncestor::macos_kern_procargs2(u32::MAX), None);
        assert_eq!(AgentAncestor::macos_kern_procargs2(0), None);
    }
}

#[test]
fn agentancestor_has_no_unsafe_code_and_forbids_unsafe_code() {
    let source = include_str!("../agentancestor.rs");
    let hits: Vec<(usize, &str)> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_unsafe_token(line))
        .map(|(idx, line)| (idx + 1, line.trim()))
        .collect();
    assert!(
        hits.is_empty(),
        "agentancestor.rs must have no unsafe blocks or functions, found: {hits:?}"
    );
    assert!(
        source.contains("#![forbid(unsafe_code)]"),
        "agentancestor.rs must forbid unsafe_code"
    );
}
