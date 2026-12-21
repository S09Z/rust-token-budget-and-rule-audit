use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_MAX_TOKENS: usize = 2_000;
pub const DEFAULT_MAX_LINES: usize = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    pub path: PathBuf,
    pub max_tokens: usize,
    pub max_lines: usize,
    pub format: OutputFormat,
    pub strict: bool,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            path: PathBuf::from("."),
            max_tokens: DEFAULT_MAX_TOKENS,
            max_lines: DEFAULT_MAX_LINES,
            format: OutputFormat::Text,
            strict: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    Run(CliOptions),
    Help,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError {
    message: String,
}

impl CliError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}

pub fn parse_args<I>(args: I) -> Result<CliAction, CliError>
where
    I: IntoIterator<Item = String>,
{
    let mut options = CliOptions::default();
    let mut path_set = false;
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(CliAction::Help),
            "-V" | "--version" => return Ok(CliAction::Version),
            "--strict" => options.strict = true,
            "--max-tokens" => {
                let value = next_value(&mut iter, "--max-tokens")?;
                options.max_tokens = parse_positive_usize("--max-tokens", &value)?;
            }
            "--max-lines" => {
                let value = next_value(&mut iter, "--max-lines")?;
                options.max_lines = parse_positive_usize("--max-lines", &value)?;
            }
            "--format" => {
                let value = next_value(&mut iter, "--format")?;
                options.format = parse_format(&value)?;
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--max-tokens=") {
                    options.max_tokens = parse_positive_usize("--max-tokens", value)?;
                } else if let Some(value) = arg.strip_prefix("--max-lines=") {
                    options.max_lines = parse_positive_usize("--max-lines", value)?;
                } else if let Some(value) = arg.strip_prefix("--format=") {
                    options.format = parse_format(value)?;
                } else if arg.starts_with('-') {
                    return Err(CliError::new(format!("unknown option: {arg}")));
                } else if path_set {
                    return Err(CliError::new(format!(
                        "unexpected extra argument: {arg} (only one target path is allowed)"
                    )));
                } else {
                    options.path = PathBuf::from(arg);
                    path_set = true;
                }
            }
        }
    }

    validate_path(&options.path)?;
    Ok(CliAction::Run(options))
}

fn next_value<I>(iter: &mut I, flag: &str) -> Result<String, CliError>
where
    I: Iterator<Item = String>,
{
    iter.next()
        .ok_or_else(|| CliError::new(format!("missing value for {flag}")))
}

fn parse_positive_usize(flag: &str, raw: &str) -> Result<usize, CliError> {
    let value = raw.parse::<usize>().map_err(|_| {
        CliError::new(format!(
            "invalid value for {flag}: '{raw}' (expected a positive integer)"
        ))
    })?;
    if value == 0 {
        return Err(CliError::new(format!(
            "invalid value for {flag}: '0' (must be greater than 0)"
        )));
    }
    Ok(value)
}

fn parse_format(raw: &str) -> Result<OutputFormat, CliError> {
    match raw {
        "text" => Ok(OutputFormat::Text),
        "json" => Ok(OutputFormat::Json),
        _ => Err(CliError::new(format!(
            "invalid value for --format: '{raw}' (expected 'text' or 'json')"
        ))),
    }
}

fn validate_path(path: &Path) -> Result<(), CliError> {
    fs::metadata(path).map_err(|err| {
        CliError::new(format!(
            "invalid or unreadable path '{}': {err}",
            path.display()
        ))
    })?;
    Ok(())
}

pub fn usage_text() -> &'static str {
    concat!(
        "Usage: ",
        env!("CARGO_PKG_NAME"),
        " [OPTIONS] [PATH]\n\n",
        "Arguments:\n",
        "  [PATH]                Target directory or file to audit [default: .]\n\n",
        "Options:\n",
        "  --max-tokens <N>      Maximum token budget (must be > 0) [default: 2000]\n",
        "  --max-lines <N>       Maximum line limit (must be > 0) [default: 80]\n",
        "  --format <text|json>  Output format [default: text]\n",
        "  --strict              Treat warnings as errors (exit code 1)\n",
        "  -h, --help            Print help\n",
        "  -V, --version         Print version\n",
    )
}

pub fn version_text() -> &'static str {
    concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn defaults_when_no_args() {
        let action = parse_args(args(&[])).expect("default args should parse");
        assert_eq!(action, CliAction::Run(CliOptions::default()));
    }

    #[test]
    fn parses_all_flags_with_separate_values() {
        let temp = std::env::temp_dir();
        let temp_str = temp.to_string_lossy().into_owned();
        let action = parse_args(args(&[
            "--max-tokens",
            "1500",
            "--max-lines",
            "120",
            "--format",
            "json",
            "--strict",
            &temp_str,
        ]))
        .expect("valid flags should parse");

        assert_eq!(
            action,
            CliAction::Run(CliOptions {
                path: temp,
                max_tokens: 1500,
                max_lines: 120,
                format: OutputFormat::Json,
                strict: true,
            })
        );
    }

    #[test]
    fn parses_equals_syntax() {
        let action = parse_args(args(&[
            "--max-tokens=500",
            "--max-lines=40",
            "--format=text",
        ]))
        .expect("equals syntax should parse");

        assert_eq!(
            action,
            CliAction::Run(CliOptions {
                path: PathBuf::from("."),
                max_tokens: 500,
                max_lines: 40,
                format: OutputFormat::Text,
                strict: false,
            })
        );
    }

    #[test]
    fn handles_help_and_version() {
        assert_eq!(parse_args(args(&["--help"])), Ok(CliAction::Help));
        assert_eq!(parse_args(args(&["-h"])), Ok(CliAction::Help));
        assert_eq!(parse_args(args(&["--version"])), Ok(CliAction::Version));
        assert_eq!(parse_args(args(&["-V"])), Ok(CliAction::Version));
    }

    #[test]
    fn rejects_zero_negative_and_non_numeric_thresholds() {
        for flag in ["--max-tokens", "--max-lines"] {
            for bad in ["0", "-1", "abc"] {
                let err =
                    parse_args(args(&[flag, bad])).expect_err("invalid threshold should fail");
                assert!(
                    err.to_string().contains(flag),
                    "error '{err}' should mention {flag}"
                );
            }
            let err = parse_args(args(&[flag])).expect_err("missing value should fail");
            assert!(err.to_string().contains("missing value"));
        }
    }

    #[test]
    fn rejects_invalid_format_and_unknown_flags() {
        let err = parse_args(args(&["--format", "yaml"])).expect_err("bad format should fail");
        assert!(err.to_string().contains("--format"));

        let err = parse_args(args(&["--format"])).expect_err("missing format should fail");
        assert!(err.to_string().contains("missing value"));

        let err = parse_args(args(&["--bogus"])).expect_err("unknown flag should fail");
        assert!(err.to_string().contains("unknown option"));
    }

    #[test]
    fn rejects_extra_positional_arguments() {
        let err = parse_args(args(&[".", "other"])).expect_err("extra path should fail");
        assert!(err.to_string().contains("unexpected extra argument"));
    }

    #[test]
    fn rejects_nonexistent_path() {
        let err = parse_args(args(&["__definitely_missing_path_for_cli_test__"]))
            .expect_err("missing path should fail");
        assert!(err.to_string().contains("invalid or unreadable path"));
    }
}
