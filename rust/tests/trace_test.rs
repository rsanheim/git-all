use std::fs;
use std::process::Command;

#[cfg(unix)]
#[test]
fn trace_reports_ordered_wait_for_blocked_repos() {
    let temp = tempfile::tempdir().expect("temp dir");

    create_delay_repos(temp.path());

    let output = Command::new(env!("CARGO_BIN_EXE_git-all"))
        .args(["-n", "3", "delay"])
        .current_dir(temp.path())
        .env("GIT_ALL_TRACE", "1")
        .output()
        .expect("git-all should run");

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(
        stdout.lines().count(),
        3,
        "expected one output line per repo: {stdout}"
    );
    let printed_repos: Vec<_> = stdout
        .lines()
        .map(|line| {
            line.split_once(']')
                .expect("repo name in output")
                .0
                .trim_start_matches('[')
                .trim()
        })
        .collect();
    assert_eq!(printed_repos, ["a", "b", "c"], "piped rows stay sorted");
    assert!(
        !stdout.contains('\u{1b}'),
        "piped output has no ANSI escapes"
    );
    assert!(
        stderr.contains("git-all-trace phase=scan"),
        "expected scan trace output: {stderr}"
    );
    assert_eq!(
        stderr
            .lines()
            .filter(|line| line.contains("git-all-trace phase=repo"))
            .count(),
        3,
        "expected one repo trace line per repo: {stderr}"
    );
    assert!(
        stderr.contains("git-all-trace phase=summary"),
        "expected summary trace output: {stderr}"
    );

    let summary = stderr
        .lines()
        .find(|line| line.contains("git-all-trace phase=summary"))
        .expect("expected summary trace line");

    let first_print_ms =
        parse_trace_u128_field(summary, "first_print_ms").expect("first_print_ms in summary");
    let delayed_repos =
        parse_trace_u128_field(summary, "delayed_repos").expect("delayed_repos in summary");
    let max_ordered_wait_ms = parse_trace_u128_field(summary, "max_ordered_wait_ms")
        .expect("max_ordered_wait_ms in summary");

    assert!(
        first_print_ms >= 700,
        "expected ordered output to wait for slow repo a before first print: {stderr}"
    );
    assert!(
        delayed_repos >= 1,
        "expected at least one repo to be delayed by ordered output: {stderr}"
    );
    assert!(
        max_ordered_wait_ms >= 500,
        "expected ordered wait to stay visible with ordered output: {stderr}"
    );
}

#[cfg(unix)]
#[test]
fn trace_file_captures_trace_output() {
    let temp = tempfile::tempdir().expect("temp dir");
    let trace_file = temp.path().join("trace.log");
    create_delay_repos(temp.path());

    let output = Command::new(env!("CARGO_BIN_EXE_git-all"))
        .args(["-n", "3", "delay"])
        .current_dir(temp.path())
        .env("GIT_ALL_TRACE_FILE", &trace_file)
        .output()
        .expect("git-all should run");

    assert!(output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("git-all-trace"),
        "trace output should go to the file sink: {stderr}"
    );

    let trace = fs::read_to_string(&trace_file).expect("trace file should be readable");
    assert!(
        trace.contains("git-all-trace phase=scan"),
        "expected scan trace output in file: {trace}"
    );
    assert!(
        trace.contains("git-all-trace phase=summary"),
        "expected summary trace output in file: {trace}"
    );
}

#[cfg(unix)]
fn create_delay_repos(root: &std::path::Path) {
    for repo in ["a", "b", "c"] {
        let repo_path = root.join(repo);

        let init_status = Command::new("git")
            .args(["init", "-q"])
            .arg(&repo_path)
            .status()
            .expect("git init should run");
        assert!(init_status.success());

        let alias = r#"!name=$(basename "$PWD"); case "$name" in a) sleep 1 ;; c) sleep 0.2 ;; *) : ;; esac; echo "$name done""#;
        let config_status = Command::new("git")
            .arg("-C")
            .arg(&repo_path)
            .args(["config", "alias.delay", alias])
            .status()
            .expect("git config should run");
        assert!(config_status.success());
    }
}

#[cfg(unix)]
fn parse_trace_u128_field(line: &str, field_name: &str) -> Option<u128> {
    line.split_whitespace().find_map(|field| {
        field
            .strip_prefix(&format!("{field_name}="))
            .and_then(|value| value.parse().ok())
    })
}

#[cfg(unix)]
#[test]
fn trace_file_reports_buffered_write_errors() {
    let temp = tempfile::tempdir().expect("temp dir");
    assert_trace_flush_error(temp.path(), &["status"]);

    fs::create_dir_all(temp.path().join("repo/.git")).unwrap();
    assert_trace_flush_error(temp.path(), &[]);
    assert_trace_flush_error(temp.path(), &["--dry-run", "status"]);
    assert_trace_flush_error(temp.path(), &["status"]);
}

#[cfg(unix)]
fn assert_trace_flush_error(root: &std::path::Path, args: &[&str]) {
    let trace_file = root.join("trace.log");
    // Allow opening the file, but fail writes with EFBIG instead of killing the process.
    let output = Command::new("sh")
        .args(["-c", r#"trap '' XFSZ && ulimit -f 0 && exec "$@""#, "sh"])
        .arg(env!("CARGO_BIN_EXE_git-all"))
        .args(args)
        .current_dir(root)
        .env("GIT_ALL_TRACE_FILE", &trace_file)
        .output()
        .expect("git-all should run");

    assert!(trace_file.exists(), "the trace file should have opened");
    fs::remove_file(trace_file).unwrap();
    assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("failed to flush trace output"), "{stderr}");
}
