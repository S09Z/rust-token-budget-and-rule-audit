use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_rust-token-budget-and-rule-audit");
static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "rtba-exit-codes-{name}-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path_str(&self) -> &str {
        self.path.to_str().expect("temp path is valid UTF-8")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("run audit binary")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn clean_target_exits_zero() {
    let dir = TempDir::new("clean");
    fs::write(
        dir.path.join("AGENTS.md"),
        "# Rules\n\nKeep changes small and verify them.\n",
    )
    .expect("write fixture");

    let output = run(&[dir.path_str()]);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).contains("Findings: none"));
    assert!(stderr(&output).is_empty());
}

#[test]
fn warnings_only_exit_zero_unless_strict() {
    let dir = TempDir::new("warnings");
    fs::write(dir.path.join("AGENTS.md"), "# Rules\n\n- Status: [TODO]\n").expect("write fixture");

    let relaxed = run(&[dir.path_str()]);
    assert_eq!(relaxed.status.code(), Some(0));
    assert!(stdout(&relaxed).contains("warning [placeholder]"));
    assert!(stderr(&relaxed).is_empty());

    let strict = run(&["--strict", dir.path_str()]);
    assert_eq!(strict.status.code(), Some(1));
    assert!(stdout(&strict).contains("warning [placeholder]"));
    assert!(stderr(&strict).is_empty());

    let strict_json = run(&["--strict", "--format", "json", dir.path_str()]);
    assert_eq!(strict_json.status.code(), Some(1));
    let json = stdout(&strict_json);
    assert!(json.contains("\"severity\":\"warning\""));
    assert!(json.contains("\"rule_id\":\"placeholder\""));
    assert!(stderr(&strict_json).is_empty());
}

#[test]
fn audit_errors_exit_one() {
    let dir = TempDir::new("errors");
    let mut content = String::new();
    for index in 1..=90 {
        content.push_str(&format!("Rule number {index} is unique.\n"));
    }
    fs::write(dir.path.join("AGENTS.md"), content).expect("write fixture");

    let output = run(&[dir.path_str()]);

    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("error [max-lines]"));
    assert!(stderr(&output).is_empty());
}

#[test]
fn invalid_cli_arguments_exit_two_with_clean_stdout() {
    let dir = TempDir::new("cli");
    let path = dir.path_str();
    let cases: [&[&str]; 6] = [
        &["--unknown-flag", path],
        &["--max-tokens", "0", path],
        &["--max-lines", "-5", path],
        &["--format", "xml", path],
        &["--max-tokens"],
        &[path, path],
    ];

    for args in cases {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
        assert!(
            output.stdout.is_empty(),
            "stdout should stay clean for {args:?}"
        );
        let err = stderr(&output);
        assert!(
            err.contains("error:"),
            "missing error message for {args:?}: {err}"
        );
        assert!(
            err.contains("Run with --help for usage information."),
            "missing usage hint for {args:?}: {err}"
        );
    }
}

#[test]
fn unreadable_target_paths_exit_two_with_clean_stdout() {
    let missing =
        std::env::temp_dir().join(format!("rtba-exit-codes-missing-{}", std::process::id()));
    let missing = missing.to_str().expect("temp path is valid UTF-8");

    let output = run(&[missing]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let err = stderr(&output);
    assert!(err.contains("invalid or unreadable path"));
    assert!(err.contains("Run with --help for usage information."));

    #[cfg(unix)]
    {
        let output = run(&["/dev/null"]);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(stderr(&output).contains("error:"));
    }
}
