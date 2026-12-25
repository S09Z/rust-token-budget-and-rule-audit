use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use crate::audit::{BudgetReport, Finding, Severity};
use crate::tokens::FileMetrics;

/// Render the human-readable terminal report.
///
/// Output follows `DESIGN.md`: a compact per-file summary table (the token column
/// shows `effective_tokens`, i.e. own tokens plus resolved `@import` targets),
/// findings grouped by file, and a token budget summary contrasting unique totals
/// with per-file effective tokens.
pub fn render_text(report: &BudgetReport) -> String {
    let mut out = String::new();
    out.push_str(&render_files_table(&report.files, &report.findings));
    out.push_str(&render_findings(&report.findings));
    out.push_str(&render_budget_summary(report));
    out
}

fn file_status(path: &Path, findings: &[Finding]) -> &'static str {
    let mut has_warning = false;
    for finding in findings {
        if finding.file.as_path() != path {
            continue;
        }
        match finding.severity {
            Severity::Error => return "error",
            Severity::Warning => has_warning = true,
        }
    }
    if has_warning { "warn" } else { "ok" }
}

fn render_files_table(files: &[FileMetrics], findings: &[Finding]) -> String {
    const HEADERS: [&str; 5] = ["FILE", "LINES", "TOKENS", "IMPORTS", "STATUS"];
    const RIGHT_ALIGN: [bool; 5] = [false, true, true, true, false];

    let rows: Vec<[String; 5]> = files
        .iter()
        .map(|file| {
            [
                file.path.display().to_string(),
                file.lines.to_string(),
                file.effective_tokens.to_string(),
                file.resolved_imports.len().to_string(),
                file_status(&file.path, findings).to_string(),
            ]
        })
        .collect();

    let mut widths = HEADERS.map(|header| header.chars().count());
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.chars().count());
        }
    }

    let mut out = String::from("Files:\n");
    let mut header_cells = [
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
    ];
    for (index, header) in HEADERS.iter().enumerate() {
        header_cells[index] = (*header).to_string();
    }
    push_table_row(&mut out, &header_cells, &widths, &RIGHT_ALIGN);
    for row in &rows {
        push_table_row(&mut out, row, &widths, &RIGHT_ALIGN);
    }
    out.push('\n');
    out
}

fn push_table_row(
    out: &mut String,
    cells: &[String; 5],
    widths: &[usize; 5],
    right_align: &[bool; 5],
) {
    let mut line = String::new();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            line.push_str("  ");
        }
        let width = widths[index];
        if right_align[index] {
            let _ = write!(line, "{cell:>width$}");
        } else if index + 1 == cells.len() {
            line.push_str(cell);
        } else {
            let _ = write!(line, "{cell:<width$}");
        }
    }
    let _ = writeln!(out, "{line}");
}

fn render_findings(findings: &[Finding]) -> String {
    if findings.is_empty() {
        return String::from("Findings: none\n\n");
    }

    let mut grouped: BTreeMap<&PathBuf, Vec<&Finding>> = BTreeMap::new();
    for finding in findings {
        grouped.entry(&finding.file).or_default().push(finding);
    }

    let mut out = String::from("Findings:\n");
    for (file, mut items) in grouped {
        items.sort_by(|a, b| {
            a.line
                .cmp(&b.line)
                .then_with(|| a.rule_id.cmp(b.rule_id))
                .then_with(|| a.message.cmp(&b.message))
        });
        let _ = writeln!(out, "  {}", file.display());
        for finding in items {
            let severity = match finding.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            };
            let line = if finding.line == 0 {
                "-".to_string()
            } else {
                finding.line.to_string()
            };
            let _ = writeln!(
                out,
                "    line {line}: {severity} [{}] {}",
                finding.rule_id, finding.message
            );
        }
    }
    out.push('\n');
    out
}

fn render_budget_summary(report: &BudgetReport) -> String {
    let mut out = String::from("Budget summary:\n");
    let _ = writeln!(out, "  Total unique tokens: {}", report.total_unique_tokens);
    if report.files.is_empty() {
        out.push_str("  Effective tokens per file: (none)\n");
        return out;
    }

    out.push_str("  Effective tokens per file:\n");
    for file in &report.files {
        let imports = file.effective_tokens.saturating_sub(file.estimated_tokens);
        let _ = writeln!(
            out,
            "    {}: {} (own: {}, imports: {})",
            file.path.display(),
            file.effective_tokens,
            file.estimated_tokens,
            imports
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_metrics(
        name: &str,
        lines: usize,
        own_tokens: usize,
        effective_tokens: usize,
        imports: &[&str],
    ) -> FileMetrics {
        FileMetrics {
            path: PathBuf::from(name),
            bytes: own_tokens * 4,
            lines,
            words: own_tokens,
            estimated_tokens: own_tokens,
            effective_tokens,
            resolved_imports: imports.iter().map(PathBuf::from).collect(),
        }
    }

    fn finding(
        file: &str,
        line: usize,
        severity: Severity,
        rule_id: &'static str,
        message: &str,
    ) -> Finding {
        Finding {
            file: PathBuf::from(file),
            line,
            severity,
            rule_id,
            message: message.to_string(),
        }
    }

    #[test]
    fn renders_snapshot_table_findings_and_budget_summary() {
        let report = BudgetReport {
            files: vec![
                file_metrics("AGENTS.md", 47, 1234, 1234, &[]),
                file_metrics("CLAUDE.md", 15, 50, 650, &["AGENTS.md"]),
                file_metrics("GEMINI.md", 15, 50, 650, &["AGENTS.md"]),
            ],
            total_unique_tokens: 1334,
            findings: vec![
                finding(
                    "CLAUDE.md",
                    0,
                    Severity::Error,
                    "max-tokens-file",
                    "effective token count 650 exceeds budget 500 (own: 50, imports: 600)",
                ),
                finding(
                    "GEMINI.md",
                    7,
                    Severity::Warning,
                    "placeholder",
                    "unfilled template placeholder '[TODO]'",
                ),
            ],
        };

        let expected = "\
Files:
FILE       LINES  TOKENS  IMPORTS  STATUS
AGENTS.md     47    1234        0  ok
CLAUDE.md     15     650        1  error
GEMINI.md     15     650        1  warn

Findings:
  CLAUDE.md
    line -: error [max-tokens-file] effective token count 650 exceeds budget 500 (own: 50, imports: 600)
  GEMINI.md
    line 7: warning [placeholder] unfilled template placeholder '[TODO]'

Budget summary:
  Total unique tokens: 1334
  Effective tokens per file:
    AGENTS.md: 1234 (own: 1234, imports: 0)
    CLAUDE.md: 650 (own: 50, imports: 600)
    GEMINI.md: 650 (own: 50, imports: 600)
";
        assert_eq!(render_text(&report), expected);
    }

    #[test]
    fn renders_empty_report_cleanly() {
        let report = BudgetReport {
            files: Vec::new(),
            total_unique_tokens: 0,
            findings: Vec::new(),
        };

        let expected = "\
Files:
FILE  LINES  TOKENS  IMPORTS  STATUS

Findings: none

Budget summary:
  Total unique tokens: 0
  Effective tokens per file: (none)
";
        assert_eq!(render_text(&report), expected);
    }

    #[test]
    fn groups_findings_by_file_and_sorts_by_line_then_rule_id() {
        let report = BudgetReport {
            files: vec![
                file_metrics("AGENTS.md", 10, 100, 100, &[]),
                file_metrics("CONTEXT.md", 5, 20, 20, &[]),
            ],
            total_unique_tokens: 120,
            findings: vec![
                finding(
                    "CONTEXT.md",
                    4,
                    Severity::Warning,
                    "placeholder",
                    "second line",
                ),
                finding(
                    "AGENTS.md",
                    9,
                    Severity::Warning,
                    "duplicate-line",
                    "later line",
                ),
                finding(
                    "AGENTS.md",
                    2,
                    Severity::Warning,
                    "stack-mismatch",
                    "earlier line",
                ),
                finding(
                    "AGENTS.md",
                    2,
                    Severity::Warning,
                    "broken-reference",
                    "same line earlier rule",
                ),
            ],
        };

        let rendered = render_text(&report);
        let findings_section = rendered
            .split("\n\n")
            .find(|section| section.starts_with("Findings:"))
            .expect("findings section should be present");

        let expected = "\
Findings:
  AGENTS.md
    line 2: warning [broken-reference] same line earlier rule
    line 2: warning [stack-mismatch] earlier line
    line 9: warning [duplicate-line] later line
  CONTEXT.md
    line 4: warning [placeholder] second line";
        assert_eq!(findings_section, expected);
    }

    #[test]
    fn status_prefers_error_over_warning_for_same_file() {
        let report = BudgetReport {
            files: vec![file_metrics("AGENTS.md", 10, 100, 100, &[])],
            total_unique_tokens: 100,
            findings: vec![
                finding("AGENTS.md", 3, Severity::Warning, "placeholder", "warn"),
                finding("AGENTS.md", 0, Severity::Error, "max-lines", "error"),
            ],
        };

        let rendered = render_text(&report);
        assert!(rendered.contains("AGENTS.md  10  100  0  error") || rendered.contains("error"));
        let table_line = rendered
            .lines()
            .find(|line| line.starts_with("AGENTS.md"))
            .expect("file row should be present");
        assert!(table_line.ends_with("error"));
    }
}
