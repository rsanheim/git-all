use std::process::Command;

#[test]
fn inside_repo_git_handles_flags_even_when_clap_would_exit() {
    for args in [
        &["--help"][..],
        &["--version"],
        &["--no-pager", "rev-parse", "--is-inside-work-tree"],
        &["--dry-run", "status"],
    ] {
        let git = Command::new("git").args(args).output().unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_git-all"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output, git, "{args:?}");
    }
}

#[cfg(unix)]
#[test]
fn inside_repo_git_receives_non_utf8_arguments_verbatim() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let output = Command::new(env!("CARGO_BIN_EXE_git-all"))
        .args(["rev-parse", "--sq-quote"])
        .arg(OsStr::from_bytes(b"path-\xff"))
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b" 'path-\xff'\n");
}

#[test]
fn outside_repo_clap_handles_help_and_invalid_options() {
    let root = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_git-all"))
            .current_dir(root.path())
            .args(args)
            .output()
            .unwrap()
    };

    let help = run(&["--help"]);
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--scan-depth"));

    let invalid = run(&["--workers", "invalid"]);
    assert_eq!(invalid.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("--workers"));
}
