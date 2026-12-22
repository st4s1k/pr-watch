use super::*;

#[test]
fn a_line_of_ps_gives_the_process_its_parent_and_its_command() {
    let all = Processes::from_ps("  12   1 Ss   /sbin/launchd\n 40  12 S+ java  -cp x Main\n");
    let wanted = [
        Process {
            pid: 12,
            ppid: 1,
            command: "/sbin/launchd".into(),
        },
        Process {
            pid: 40,
            ppid: 12,
            command: "java -cp x Main".into(),
        },
    ];
    assert_eq!(all.0, wanted);
}

#[test]
fn a_process_that_ended_and_waits_for_its_parent_is_not_listed() {
    let all = Processes::from_ps("12 1 Z+ (sh)\n13 1 S sh\n");
    assert!(!all.has(12));
    assert!(all.has(13));
}

#[test]
fn the_ancestors_go_up_to_the_root_and_end_in_a_ring() {
    let all = Processes::from_ps("4 3 S d\n3 2 S c\n2 0 S b\n8 9 S x\n9 8 S y\n");
    assert_eq!(all.ancestors(4), [3, 2]);
    assert_eq!(all.ancestors(8), [9, 8]);
    assert_eq!(all.ancestors(77), Vec::<u32>::new());
}

#[test]
fn a_windows_command_starts_with_the_programs_name_whatever_folder_it_lives_in() {
    for (file, line, wanted) in [
        (
            "sh.exe",
            r#""C:\Program Files\Git\bin\sh.exe" -c "read line" Launcher"#,
            r#"sh -c "read line" Launcher"#,
        ),
        ("java.exe", r"java -cp x\y Main", r"java -cp x\y Main"),
        ("Python.EXE", r"C:\py\Python.EXE", "Python"),
        ("System", "", "System"),
    ] {
        assert_eq!(Process::command_on_windows(file, line), wanted, "{line}");
    }
}

#[test]
fn an_app_beside_is_another_process_of_the_same_program() {
    let program = std::path::Path::new("/A/PR Watch.app/Contents/MacOS/PR Watch");
    let own = "40 1 S /A/PR Watch.app/Contents/MacOS/PR Watch window --after-pid 12\n";
    let other = "41 1 S /A/PR Watch.app/Contents/MacOS/PR Watch --relaunched hidden\n";

    assert!(!Processes::from_ps(own).has_app_beside(program, 40));
    assert!(Processes::from_ps(&format!("{own}{other}")).has_app_beside(program, 40));
}
