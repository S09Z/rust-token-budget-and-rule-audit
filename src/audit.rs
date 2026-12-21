use std::path::PathBuf;

use crate::cli::CliOptions;
use crate::tokens::{FileMetrics, TokenSummary};

pub const RULE_MAX_LINES: &str = "max-lines";
pub const RULE_MAX_TOKENS_FILE: &str = "max-tokens-file";
pub const RULE_MAX_TOKENS_TOTAL: &str = "max-tokens-total";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub file: PathBuf,
    pub line: usize,
    pub severity: Severity,
    pub rule_id: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetReport {
    pub files: Vec<FileMetrics>,
    pub total_unique_tokens: usize,
    pub findings: Vec<Finding>,
}

impl BudgetReport {
    pub fn has_errors(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Error)
    }

    pub fn has_warnings(&self) -> bool {
        self.findings
            .iter()
            .any(|f| f.severity == Severity::Warning)
    }

    pub fn should_fail(&self, strict: bool) -> bool {
        self.has_errors() || (strict && self.has_warnings())
    }
}

/// Run budget and size checks over measured token metrics.
///
/// - Per-file line count is checked against `options.max_lines`.
/// - Per-file `effective_tokens` (including resolved `@include` imports) is checked against `options.max_tokens`.
/// - `total_unique_tokens` (deduplicated across shared imports) is checked against `options.max_tokens`.
pub fn audit_budget(summary: &TokenSummary, options: &CliOptions) -> BudgetReport {
    let mut findings = Vec::new();

    for file in &summary.files {
        if file.lines > options.max_lines {
            findings.push(Finding {
                file: file.path.clone(),
                line: 0,
                severity: Severity::Error,
                rule_id: RULE_MAX_LINES,
                message: format!(
                    "line count {} exceeds limit {}",
                    file.lines, options.max_lines
                ),
            });
        }

        if file.effective_tokens > options.max_tokens {
            let detail = if file.effective_tokens > file.estimated_tokens {
                format!(
                    " (own: {}, imports: {})",
                    file.estimated_tokens,
                    file.effective_tokens - file.estimated_tokens
                )
            } else {
                String::new()
            };
            findings.push(Finding {
                file: file.path.clone(),
                line: 0,
                severity: Severity::Error,
                rule_id: RULE_MAX_TOKENS_FILE,
                message: format!(
                    "effective token count {} exceeds budget {}{}",
                    file.effective_tokens, options.max_tokens, detail
                ),
            });
        }
    }

    if summary.total_unique_tokens > options.max_tokens {
        findings.push(Finding {
            file: options.path.clone(),
            line: 0,
            severity: Severity::Error,
            rule_id: RULE_MAX_TOKENS_TOTAL,
            message: format!(
                "total unique token count {} exceeds budget {}",
                summary.total_unique_tokens, options.max_tokens
            ),
        });
    }

    BudgetReport {
        files: summary.files.clone(),
        total_unique_tokens: summary.total_unique_tokens,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_metrics(name: &str, lines: usize, own: usize, effective: usize) -> FileMetrics {
        FileMetrics {
            path: PathBuf::from(name),
            bytes: own * 4,
            lines,
            words: own,
            estimated_tokens: own,
            effective_tokens: effective,
            resolved_imports: Vec::new(),
        }
    }

    fn options(max_lines: usize, max_tokens: usize, strict: bool) -> CliOptions {
        CliOptions {
            path: PathBuf::from("."),
            max_tokens,
            max_lines,
            format: crate::cli::OutputFormat::Text,
            strict,
        }
    }

    #[test]
    fn line_limit_boundary_under_equal_over() {
        let opts = options(80, 2_000, false);

        for lines in [79, 80] {
            let summary = TokenSummary {
                files: vec![file_metrics("AGENTS.md", lines, 100, 100)],
                total_unique_tokens: 100,
            };
            let report = audit_budget(&summary, &opts);
            assert!(
                report.findings.is_empty(),
                "expected no findings for lines={lines}"
            );
            assert!(!report.should_fail(false));
        }

        let summary = TokenSummary {
            files: vec![file_metrics("AGENTS.md", 81, 100, 100)],
            total_unique_tokens: 100,
        };
        let report = audit_budget(&summary, &opts);
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].rule_id, RULE_MAX_LINES);
        assert_eq!(report.findings[0].severity, Severity::Error);
        assert!(report.should_fail(false));
    }

    #[test]
    fn per_file_token_budget_boundary_under_equal_over() {
        let opts = options(80, 500, false);

        for tokens in [499, 500] {
            let summary = TokenSummary {
                files: vec![file_metrics("CLAUDE.md", 10, 50, tokens)],
                total_unique_tokens: tokens,
            };
            let report = audit_budget(&summary, &opts);
            assert!(
                report.findings.is_empty(),
                "expected no findings for tokens={tokens}"
            );
        }

        let summary = TokenSummary {
            files: vec![file_metrics("CLAUDE.md", 10, 50, 501)],
            total_unique_tokens: 400,
        };
        let report = audit_budget(&summary, &opts);
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].rule_id, RULE_MAX_TOKENS_FILE);
        assert!(report.findings[0].message.contains("own: 50, imports: 451"));
    }

    #[test]
    fn total_unique_token_budget_boundary_under_equal_over() {
        let opts = options(80, 1_000, false);

        for total in [999, 1_000] {
            let summary = TokenSummary {
                files: vec![
                    file_metrics("AGENTS.md", 20, 400, 400),
                    file_metrics("CONTEXT.md", 20, total - 400, total - 400),
                ],
                total_unique_tokens: total,
            };
            let report = audit_budget(&summary, &opts);
            assert!(
                report.findings.is_empty(),
                "expected no findings for total={total}"
            );
        }

        let summary = TokenSummary {
            files: vec![
                file_metrics("AGENTS.md", 20, 600, 600),
                file_metrics("CONTEXT.md", 20, 401, 401),
            ],
            total_unique_tokens: 1_001,
        };
        let report = audit_budget(&summary, &opts);
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].rule_id, RULE_MAX_TOKENS_TOTAL);
        assert_eq!(report.findings[0].file, PathBuf::from("."));
    }

    #[test]
    fn shared_imports_do_not_double_count_total_budget() {
        // AGENTS.md (600) is shared by CLAUDE.md (50) and GEMINI.md (50).
        // Naive sum of effective tokens = 600 + 650 + 650 = 1900 (> 1000).
        // Unique total = 600 + 50 + 50 = 700 (<= 1000).
        let opts = options(80, 1_000, false);
        let summary = TokenSummary {
            files: vec![
                file_metrics("AGENTS.md", 30, 600, 600),
                file_metrics("CLAUDE.md", 5, 50, 650),
                file_metrics("GEMINI.md", 5, 50, 650),
            ],
            total_unique_tokens: 700,
        };

        let report = audit_budget(&summary, &opts);
        assert!(report.findings.is_empty());
        assert_eq!(report.total_unique_tokens, 700);
        assert_eq!(report.files[1].effective_tokens, 650);
        assert_eq!(report.files[2].effective_tokens, 650);
    }

    #[test]
    fn should_fail_respects_strict_flag() {
        let warning_only = BudgetReport {
            files: Vec::new(),
            total_unique_tokens: 0,
            findings: vec![Finding {
                file: PathBuf::from("AGENTS.md"),
                line: 1,
                severity: Severity::Warning,
                rule_id: "sample-warning",
                message: "warning".to_string(),
            }],
        };

        assert!(!warning_only.has_errors());
        assert!(warning_only.has_warnings());
        assert!(!warning_only.should_fail(false));
        assert!(warning_only.should_fail(true));
    }
}
