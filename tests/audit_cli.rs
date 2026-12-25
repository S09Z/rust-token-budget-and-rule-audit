use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_rust-token-budget-and-rule-audit");

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("failed to execute binary")
}

fn stdout_str(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr_str(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn clean_minimal_rust_repo_exits_zero_with_no_findings() {
    let fixture = fixture_path("clean_rust_repo");
    let fixture_arg = fixture.to_string_lossy().into_owned();

    let out = run(&[&fixture_arg]);
    assert_eq!(out.status.code(), Some(0));
    assert!(stderr_str(&out).is_empty());

    let stdout = stdout_str(&out);
    assert!(stdout.contains("Findings: none"), "stdout:\n{stdout}");
    assert!(stdout.contains("AGENTS.md"), "stdout:\n{stdout}");
    assert!(stdout.contains("CLAUDE.md"), "stdout:\n{stdout}");
    assert!(stdout.contains("GEMINI.md"), "stdout:\n{stdout}");

    let json_out = run(&["--format", "json", &fixture_arg]);
    assert_eq!(json_out.status.code(), Some(0));
    assert!(stderr_str(&json_out).is_empty());
    let json = stdout_str(&json_out);
    assert!(
        json.contains("\"finding_count\":0,\"error_count\":0,\"warning_count\":0"),
        "json:\n{json}"
    );
}

#[test]
fn over_budget_broken_import_and_dangling_ref_exits_one() {
    let fixture = fixture_path("broken_over_budget");
    let fixture_arg = fixture.to_string_lossy().into_owned();

    let out = run(&[&fixture_arg]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_str(&out).is_empty());

    let stdout = stdout_str(&out);
    assert!(stdout.contains("error [max-lines]"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("error [broken-import]"),
        "stdout:\n{stdout}"
    );
    assert!(stdout.contains("missing_rules.md"), "stdout:\n{stdout}");
    assert!(
        stdout.contains("warning [broken-reference]"),
        "stdout:\n{stdout}"
    );
    assert!(
        stdout.contains(".ai/rules/frontend.md"),
        "stdout:\n{stdout}"
    );
}

#[test]
fn circular_include_reports_graceful_error_without_overflow() {
    let fixture = fixture_path("circular_include");
    let fixture_arg = fixture.to_string_lossy().into_owned();

    let out = run(&[&fixture_arg]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr_str(&out).is_empty());

    let stdout = stdout_str(&out);
    assert!(
        stdout.contains("error [circular-import]"),
        "stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("circular @import detected:"),
        "stdout:\n{stdout}"
    );
}

#[test]
fn warnings_only_repo_passes_by_default_and_fails_with_strict() {
    let fixture = fixture_path("warnings_only");
    let fixture_arg = fixture.to_string_lossy().into_owned();

    let normal = run(&[&fixture_arg]);
    assert_eq!(normal.status.code(), Some(0));
    assert!(stderr_str(&normal).is_empty());
    let normal_stdout = stdout_str(&normal);
    assert!(
        normal_stdout.contains("warning [placeholder]"),
        "stdout:\n{normal_stdout}"
    );
    assert!(
        normal_stdout.contains("warning [stack-mismatch]"),
        "stdout:\n{normal_stdout}"
    );

    let strict = run(&["--strict", &fixture_arg]);
    assert_eq!(strict.status.code(), Some(1));
    assert!(stderr_str(&strict).is_empty());
    let strict_stdout = stdout_str(&strict);
    assert!(
        strict_stdout.contains("warning [placeholder]"),
        "stdout:\n{strict_stdout}"
    );
    assert!(
        strict_stdout.contains("warning [stack-mismatch]"),
        "stdout:\n{strict_stdout}"
    );

    let strict_json = run(&["--strict", "--format", "json", &fixture_arg]);
    assert_eq!(strict_json.status.code(), Some(1));
    assert!(stderr_str(&strict_json).is_empty());
    let json = stdout_str(&strict_json);
    assert!(
        json.contains("\"finding_count\":2,\"error_count\":0,\"warning_count\":2"),
        "json:\n{json}"
    );
}
