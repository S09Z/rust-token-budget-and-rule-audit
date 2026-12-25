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

/// Render the machine-readable JSON report.
///
/// Keys follow `DESIGN.md`: `version`, `summary`, `files`, `findings`.
/// File order matches `BudgetReport::files` (already sorted by discovery) and
/// findings are grouped and sorted exactly like [`render_text`]. The output is a
/// single compact JSON object terminated by a newline.
pub fn render_json(report: &BudgetReport) -> String {
    let error_count = report
        .findings
        .iter()
        .filter(|finding| finding.severity == Severity::Error)
        .count();
    let warning_count = report
        .findings
        .iter()
        .filter(|finding| finding.severity == Severity::Warning)
        .count();

    let mut out = String::from("{\"version\":");
    push_json_string(&mut out, env!("CARGO_PKG_VERSION"));
    out.push_str(",\"summary\":{\"total_unique_tokens\":");
    let _ = write!(out, "{}", report.total_unique_tokens);
    let _ = write!(out, ",\"file_count\":{}", report.files.len());
    let _ = write!(out, ",\"finding_count\":{}", report.findings.len());
    let _ = write!(out, ",\"error_count\":{error_count}");
    let _ = write!(out, ",\"warning_count\":{warning_count}");
    out.push_str("},\"files\":[");

    for (index, file) in report.files.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        let path = file.path.to_string_lossy();
        out.push_str("{\"path\":");
        push_json_string(&mut out, &path);
        let _ = write!(out, ",\"lines\":{}", file.lines);
        let _ = write!(out, ",\"bytes\":{}", file.bytes);
        let _ = write!(out, ",\"words\":{}", file.words);
        let _ = write!(out, ",\"estimated_tokens\":{}", file.estimated_tokens);
        let _ = write!(out, ",\"effective_tokens\":{}", file.effective_tokens);
        out.push_str(",\"imports\":[");
        for (import_index, import) in file.resolved_imports.iter().enumerate() {
            if import_index > 0 {
                out.push(',');
            }
            let import_path = import.to_string_lossy();
            push_json_string(&mut out, &import_path);
        }
        out.push_str("],\"status\":");
        push_json_string(&mut out, file_status(&file.path, &report.findings));
        out.push('}');
    }

    out.push_str("],\"findings\":[");
    let mut first = true;
    for items in grouped_findings(&report.findings).values() {
        for finding in items {
            if !first {
                out.push(',');
            }
            first = false;
            let path = finding.file.to_string_lossy();
            out.push_str("{\"file\":");
            push_json_string(&mut out, &path);
            let _ = write!(out, ",\"line\":{}", finding.line);
            out.push_str(",\"severity\":");
            push_json_string(&mut out, severity_label(finding.severity));
            out.push_str(",\"rule_id\":");
            push_json_string(&mut out, finding.rule_id);
            out.push_str(",\"message\":");
            push_json_string(&mut out, &finding.message);
            out.push('}');
        }
    }
    out.push_str("]}\n");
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

fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

fn grouped_findings(findings: &[Finding]) -> BTreeMap<&PathBuf, Vec<&Finding>> {
    let mut grouped: BTreeMap<&PathBuf, Vec<&Finding>> = BTreeMap::new();
    for finding in findings {
        grouped.entry(&finding.file).or_default().push(finding);
    }
    for items in grouped.values_mut() {
        items.sort_by(|a, b| {
            a.line
                .cmp(&b.line)
                .then_with(|| a.rule_id.cmp(b.rule_id))
                .then_with(|| a.message.cmp(&b.message))
        });
    }
    grouped
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            ch if (ch as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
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

    let mut out = String::from("Findings:\n");
    for (file, items) in grouped_findings(findings) {
        let _ = writeln!(out, "  {}", file.display());
        for finding in items {
            let severity = severity_label(finding.severity);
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

    fn is_balanced_json(json: &str) -> bool {
        let mut stack = Vec::new();
        let mut in_string = false;
        let mut escaped = false;

        for ch in json.chars() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '{' => stack.push('}'),
                '[' => stack.push(']'),
                '}' | ']' if stack.pop() != Some(ch) => return false,
                _ => {}
            }
        }
        !in_string && stack.is_empty()
    }

    #[test]
    fn renders_json_snapshot_with_schema() {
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

        let rendered = render_json(&report);
        let expected = r#"{"version":"__VERSION__","summary":{"total_unique_tokens":1334,"file_count":3,"finding_count":2,"error_count":1,"warning_count":1},"files":[{"path":"AGENTS.md","lines":47,"bytes":4936,"words":1234,"estimated_tokens":1234,"effective_tokens":1234,"imports":[],"status":"ok"},{"path":"CLAUDE.md","lines":15,"bytes":200,"words":50,"estimated_tokens":50,"effective_tokens":650,"imports":["AGENTS.md"],"status":"error"},{"path":"GEMINI.md","lines":15,"bytes":200,"words":50,"estimated_tokens":50,"effective_tokens":650,"imports":["AGENTS.md"],"status":"warn"}],"findings":[{"file":"CLAUDE.md","line":0,"severity":"error","rule_id":"max-tokens-file","message":"effective token count 650 exceeds budget 500 (own: 50, imports: 600)"},{"file":"GEMINI.md","line":7,"severity":"warning","rule_id":"placeholder","message":"unfilled template placeholder '[TODO]'"}]}
"#
        .replace("__VERSION__", env!("CARGO_PKG_VERSION"));
        assert_eq!(rendered, expected);
        assert!(is_balanced_json(&rendered));
    }

    #[test]
    fn renders_empty_json_report_with_zero_counts_and_empty_arrays() {
        let report = BudgetReport {
            files: Vec::new(),
            total_unique_tokens: 0,
            findings: Vec::new(),
        };

        let rendered = render_json(&report);
        let expected = r#"{"version":"__VERSION__","summary":{"total_unique_tokens":0,"file_count":0,"finding_count":0,"error_count":0,"warning_count":0},"files":[],"findings":[]}
"#
        .replace("__VERSION__", env!("CARGO_PKG_VERSION"));
        assert_eq!(rendered, expected);
        assert!(is_balanced_json(&rendered));
    }

    #[test]
    fn json_escapes_strings_and_handles_unicode() {
        let message = "quote \" slash \\ newline \n tab \t ctrl \u{0001} thai สวัสดี";
        let odd_path = "odd\"dir\\file.md";
        let report = BudgetReport {
            files: vec![file_metrics(odd_path, 1, 1, 1, &["import\\one.md"])],
            total_unique_tokens: 1,
            findings: vec![finding(
                odd_path,
                3,
                Severity::Warning,
                "placeholder",
                message,
            )],
        };

        let rendered = render_json(&report);
        assert!(rendered.contains(r#""path":"odd\"dir\\file.md""#));
        assert!(rendered.contains(r#""imports":["import\\one.md"]"#));
        assert!(
            rendered.contains(
                r#""message":"quote \" slash \\ newline \n tab \t ctrl \u0001 thai สวัสดี""#
            )
        );
        assert!(is_balanced_json(&rendered));
    }

    #[test]
    fn json_matches_text_mode_fields_and_finding_order() {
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

        let text = render_text(&report);
        let json = render_json(&report);
        assert!(is_balanced_json(&json));

        for file in &report.files {
            let path = file.path.display().to_string();
            assert!(json.contains(&format!("\"path\":\"{path}\"")));
            assert!(text.contains(&path));
            assert!(json.contains(&format!("\"lines\":{}", file.lines)));
            assert!(json.contains(&format!("\"effective_tokens\":{}", file.effective_tokens)));
        }

        for finding in &report.findings {
            assert!(json.contains(&format!("\"rule_id\":\"{}\"", finding.rule_id)));
            assert!(text.contains(finding.rule_id));
            assert!(json.contains(&finding.message));
            assert!(text.contains(&finding.message));
        }

        assert!(json.contains(&format!(
            "\"total_unique_tokens\":{}",
            report.total_unique_tokens
        )));
        assert!(text.contains(&format!(
            "Total unique tokens: {}",
            report.total_unique_tokens
        )));
        assert_eq!(
            json.matches("\"severity\":\"warning\"").count(),
            report.findings.len()
        );

        let ordered_rules = [
            "broken-reference",
            "stack-mismatch",
            "duplicate-line",
            "placeholder",
        ];
        let text_findings = text
            .split("\n\n")
            .find(|section| section.starts_with("Findings:"))
            .expect("findings section should be present");

        let json_positions: Vec<usize> = ordered_rules
            .iter()
            .map(|rule_id| {
                json.find(&format!("\"rule_id\":\"{rule_id}\""))
                    .expect("rule id should appear in JSON findings")
            })
            .collect();
        assert!(json_positions.windows(2).all(|pair| pair[0] < pair[1]));

        let text_positions: Vec<usize> = ordered_rules
            .iter()
            .map(|rule_id| {
                text_findings
                    .find(rule_id)
                    .expect("rule id should appear in text findings")
            })
            .collect();
        assert!(text_positions.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
