use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::cli::CliOptions;
use crate::discover::DiscoveryResult;
use crate::tokens::{FileMetrics, TokenSummary};

pub const RULE_MAX_LINES: &str = "max-lines";
pub const RULE_MAX_TOKENS_FILE: &str = "max-tokens-file";
pub const RULE_MAX_TOKENS_TOTAL: &str = "max-tokens-total";
pub const RULE_BROKEN_IMPORT: &str = "broken-import";
pub const RULE_CIRCULAR_IMPORT: &str = "circular-import";
pub const RULE_BROKEN_REFERENCE: &str = "broken-reference";
pub const RULE_PLACEHOLDER: &str = "placeholder";
pub const RULE_DUPLICATE_LINE: &str = "duplicate-line";
pub const RULE_STACK_MISMATCH: &str = "stack-mismatch";

const MIN_DUPLICATE_LINE_CHARS: usize = 24;
const NODE_STACK_TERMS: &[&str] = &[
    "pnpm",
    "Next.js",
    "apps/web",
    "apps/api",
    "packages/shared",
    "Prisma",
    "PostgreSQL",
    "Vitest",
    "Playwright",
];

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

/// Check `@import` integrity, circular imports, and relative markdown/inline-code path references.
///
/// - Missing `@import` directives emit `broken-import` (`Severity::Error`).
/// - Circular `@import` chains emit `circular-import` (`Severity::Error`).
/// - Missing relative file/path references in markdown emit `broken-reference` (`Severity::Warning`).
pub fn audit_references(discovery: &DiscoveryResult, root: &Path) -> io::Result<Vec<Finding>> {
    let mut findings = Vec::new();
    let root_dir = if root.is_dir() {
        root
    } else {
        root.parent().unwrap_or_else(|| Path::new("."))
    };

    for cycle in &discovery.cycles {
        let chain_text = cycle
            .chain
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(" -> ");
        findings.push(Finding {
            file: cycle.from.clone(),
            line: cycle.line,
            severity: Severity::Error,
            rule_id: RULE_CIRCULAR_IMPORT,
            message: format!("circular @import detected: {chain_text}"),
        });
    }

    for file in &discovery.files {
        for directive in &file.imports {
            if directive.resolved_path.is_none() {
                findings.push(Finding {
                    file: file.path.clone(),
                    line: directive.line,
                    severity: Severity::Error,
                    rule_id: RULE_BROKEN_IMPORT,
                    message: format!("broken @import target '{}'", directive.raw_target),
                });
            }
        }

        let raw_bytes = fs::read(&file.path)?;
        let content = String::from_utf8_lossy(&raw_bytes);
        let parent = file.path.parent().unwrap_or_else(|| Path::new("."));

        for (line, reference) in extract_references(&content) {
            let clean = strip_anchor(&reference);
            if clean.is_empty() {
                continue;
            }
            let relative_to_file = parent.join(clean);
            let relative_to_root = root_dir.join(clean);
            if !relative_to_file.exists() && !relative_to_root.exists() {
                findings.push(Finding {
                    file: file.path.clone(),
                    line,
                    severity: Severity::Warning,
                    rule_id: RULE_BROKEN_REFERENCE,
                    message: format!("broken relative reference '{reference}'"),
                });
            }
        }
    }

    Ok(findings)
}

/// Check template hygiene, cross-file duplicate non-trivial lines, and stack mismatches.
///
/// - Unfilled template placeholders outside code blocks emit `placeholder` (`Severity::Warning`).
/// - Exact duplicate non-trivial lines across rule files emit `duplicate-line` (`Severity::Warning`).
/// - JS/Node stack references in a Rust-only repo (`Cargo.toml` without `package.json`) emit
///   `stack-mismatch` (`Severity::Warning`).
pub fn audit_hygiene(discovery: &DiscoveryResult, root: &Path) -> io::Result<Vec<Finding>> {
    let root_dir = if root.is_dir() {
        root
    } else {
        root.parent().unwrap_or_else(|| Path::new("."))
    };
    let check_rust_stack =
        root_dir.join("Cargo.toml").is_file() && !root_dir.join("package.json").is_file();

    let mut findings = Vec::new();
    let mut loaded_files = Vec::with_capacity(discovery.files.len());

    for file in &discovery.files {
        let raw_bytes = fs::read(&file.path)?;
        let content = String::from_utf8_lossy(&raw_bytes).into_owned();

        for (line, token) in find_placeholders(&content) {
            findings.push(Finding {
                file: file.path.clone(),
                line,
                severity: Severity::Warning,
                rule_id: RULE_PLACEHOLDER,
                message: format!("unfilled template placeholder '{token}'"),
            });
        }

        if check_rust_stack {
            for (line, term) in find_stack_mismatches(&content) {
                findings.push(Finding {
                    file: file.path.clone(),
                    line,
                    severity: Severity::Warning,
                    rule_id: RULE_STACK_MISMATCH,
                    message: format!(
                        "references '{term}' in a Rust-only repository (Cargo.toml without package.json)"
                    ),
                });
            }
        }

        loaded_files.push((file.path.clone(), content));
    }

    findings.extend(find_duplicate_lines(&loaded_files));
    Ok(findings)
}

/// Detect unfilled template placeholders such as `[TODO]`, `[TBD]`, `[อธิบาย ...]`,
/// or `[...]` outside fenced code blocks and inline code spans.
pub fn find_placeholders(content: &str) -> Vec<(usize, String)> {
    let mut matches = Vec::new();
    let mut active_fence: Option<char> = None;

    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(fence_char) = active_fence {
            if is_closing_fence(trimmed, fence_char) {
                active_fence = None;
            }
            continue;
        }
        if let Some(fence_char) = opening_fence_char(trimmed) {
            active_fence = Some(fence_char);
            continue;
        }

        let stripped = strip_inline_code_spans(line);
        let mut rest = stripped.as_str();

        while let Some(open) = rest.find('[') {
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find(']') else {
                break;
            };
            let inner = after_open[..close].trim();
            let after_close = &after_open[close + 1..];

            // Skip markdown links `[text](url)` and checkboxes `[ ]` / `[x]`.
            if !after_close.starts_with('(') && is_placeholder_inner(inner) {
                matches.push((idx + 1, format!("[{inner}]")));
            }
            rest = after_close;
        }
    }

    matches
}

fn is_placeholder_inner(inner: &str) -> bool {
    if inner.is_empty()
        || inner.eq_ignore_ascii_case("x")
        || inner.contains("...")
        || inner.contains('…')
    {
        return !inner.is_empty() && !inner.eq_ignore_ascii_case("x");
    }

    let upper = inner.to_ascii_uppercase();
    if upper == "TODO"
        || upper == "TBD"
        || upper == "FIXME"
        || upper == "XXX"
        || upper.starts_with("TODO:")
        || upper.starts_with("TODO ")
        || upper.starts_with("TBD:")
        || upper.starts_with("TBD ")
        || upper.starts_with("FIXME:")
        || upper.starts_with("FIXME ")
    {
        return true;
    }

    const THAI_PREFIXES: &[&str] = &["อธิบาย", "ระบุ", "อัปเดต", "ข้อควรระวัง", "ชื่อ"];
    THAI_PREFIXES.iter().any(|prefix| inner.starts_with(prefix))
}

fn strip_inline_code_spans(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_code = false;

    for ch in line.chars() {
        if ch == '`' {
            in_code = !in_code;
            continue;
        }
        if !in_code {
            out.push(ch);
        }
    }

    out
}

fn find_duplicate_lines(files: &[(PathBuf, String)]) -> Vec<Finding> {
    let mut first_seen: HashMap<String, (PathBuf, usize)> = HashMap::new();
    let mut findings = Vec::new();

    for (path, content) in files {
        let mut active_fence: Option<char> = None;

        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            if let Some(fence_char) = active_fence {
                if is_closing_fence(trimmed, fence_char) {
                    active_fence = None;
                }
                continue;
            }
            if let Some(fence_char) = opening_fence_char(trimmed) {
                active_fence = Some(fence_char);
                continue;
            }

            if !is_nontrivial_line(trimmed) {
                continue;
            }

            if let Some((orig_path, orig_line)) = first_seen.get(trimmed) {
                if orig_path != path {
                    findings.push(Finding {
                        file: path.clone(),
                        line: idx + 1,
                        severity: Severity::Warning,
                        rule_id: RULE_DUPLICATE_LINE,
                        message: format!(
                            "duplicate line also found in {}:{}",
                            orig_path.display(),
                            orig_line
                        ),
                    });
                }
            } else {
                first_seen.insert(trimmed.to_string(), (path.clone(), idx + 1));
            }
        }
    }

    findings
}

fn is_nontrivial_line(trimmed: &str) -> bool {
    if trimmed.chars().count() < MIN_DUPLICATE_LINE_CHARS {
        return false;
    }
    if trimmed.starts_with('@') || trimmed.starts_with('#') || trimmed.starts_with('|') {
        return false;
    }
    !trimmed
        .chars()
        .all(|c| c == '-' || c == '*' || c == '_' || c == '=' || c.is_whitespace())
}

fn find_stack_mismatches(content: &str) -> Vec<(usize, &'static str)> {
    let mut matches = Vec::new();
    let mut active_fence: Option<char> = None;

    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(fence_char) = active_fence {
            if is_closing_fence(trimmed, fence_char) {
                active_fence = None;
            }
            continue;
        }
        if let Some(fence_char) = opening_fence_char(trimmed) {
            active_fence = Some(fence_char);
            continue;
        }

        let lower = line.to_ascii_lowercase();
        for term in NODE_STACK_TERMS {
            if lower.contains(&term.to_ascii_lowercase()) {
                matches.push((idx + 1, *term));
            }
        }
    }

    matches
}

/// Extract relative path references from markdown links `[text](target)` and inline code spans.
/// Skips fenced code blocks, external URLs, anchor-only links, and glob placeholders.
/// Returns `(1-based line number, raw reference)` pairs.
pub fn extract_references(content: &str) -> Vec<(usize, String)> {
    let mut refs = Vec::new();
    let mut active_fence: Option<char> = None;

    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();

        if let Some(fence_char) = active_fence {
            if is_closing_fence(trimmed, fence_char) {
                active_fence = None;
            }
            continue;
        }

        if let Some(fence_char) = opening_fence_char(trimmed) {
            active_fence = Some(fence_char);
            continue;
        }

        let mut seen_on_line = HashSet::new();

        for target in extract_markdown_link_targets(line) {
            if !should_ignore_reference(&target) && seen_on_line.insert(target.clone()) {
                refs.push((idx + 1, target));
            }
        }

        for code in extract_inline_code_spans(line) {
            if is_candidate_path(&code)
                && !should_ignore_reference(&code)
                && seen_on_line.insert(code.clone())
            {
                refs.push((idx + 1, code));
            }
        }
    }

    refs
}

fn extract_markdown_link_targets(line: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut rest = line;

    while let Some(open_bracket) = rest.find("](") {
        let after = &rest[open_bracket + 2..];
        let Some(close_paren) = after.find(')') else {
            break;
        };
        let raw_target = after[..close_paren].trim();
        let target = raw_target
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_matches(|c| c == '<' || c == '>');
        if !target.is_empty() {
            targets.push(target.to_string());
        }
        rest = &after[close_paren + 1..];
    }

    targets
}

fn extract_inline_code_spans(line: &str) -> Vec<String> {
    let mut spans = Vec::new();
    let mut parts = line.split('`');
    let _ = parts.next();

    while let Some(code) = parts.next() {
        let trimmed = code.trim();
        if !trimmed.is_empty() {
            spans.push(trimmed.to_string());
        }
        // Skip the text outside backticks before the next code span.
        if parts.next().is_none() {
            break;
        }
    }

    spans
}

fn is_candidate_path(text: &str) -> bool {
    if text.contains(char::is_whitespace) {
        return false;
    }
    if text.starts_with('-') || text.starts_with('@') || text.starts_with('#') {
        return false;
    }
    let clean = strip_anchor(text);
    !clean.is_empty() && (clean.contains('/') || clean.ends_with(".md"))
}

fn should_ignore_reference(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    if raw.is_empty()
        || raw.starts_with('#')
        || raw.starts_with('@')
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || lower.starts_with("file://")
    {
        return true;
    }

    raw.contains('*')
        || raw.contains('?')
        || raw.contains('{')
        || raw.contains('}')
        || raw.contains('<')
        || raw.contains('>')
}

fn strip_anchor(raw: &str) -> &str {
    raw.split('#').next().unwrap_or("")
}

fn opening_fence_char(trimmed: &str) -> Option<char> {
    if trimmed.starts_with("```") {
        Some('`')
    } else if trimmed.starts_with("~~~") {
        Some('~')
    } else {
        None
    }
}

fn is_closing_fence(trimmed: &str, fence_char: char) -> bool {
    let marker = if fence_char == '`' { "```" } else { "~~~" };
    trimmed.starts_with(marker)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discover::discover;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "rule_audit_audit_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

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

    #[test]
    fn extracts_markdown_links_and_inline_paths_ignoring_urls_anchors_globs_and_fences() {
        let content = "\
See [docs](https://example.com/page) and [http](http://example.com)\r\n\
Jump to [section](#overview) or `.ai/rules/*.md`\r\n\
Valid ref [context](CONTEXT.md#goals) and `.ai/HANDOFF.md`\r\n\
```md\r\n\
[ignored](missing_in_fence.md) and `.ai/rules/ignored.md`\r\n\
```\r\n\
Inline `@AGENTS.md` and `<= 80` should be ignored\r\n\
Broken [missing](docs/missing.md) on line 8\r\n";

        let refs = extract_references(content);
        assert_eq!(
            refs,
            vec![
                (3, "CONTEXT.md#goals".to_string()),
                (3, ".ai/HANDOFF.md".to_string()),
                (8, "docs/missing.md".to_string()),
            ]
        );
    }

    #[test]
    fn audit_references_detects_broken_import_and_circular_import() {
        let root = make_temp_dir("broken_and_circular");
        fs::write(root.join("CLAUDE.md"), "@AGENTS.md\n@missing.md\n").expect("write CLAUDE.md");
        fs::write(root.join("AGENTS.md"), "@CLAUDE.md\n").expect("write AGENTS.md");

        let discovery = discover(&root).expect("discover");
        let findings = audit_references(&discovery, &root).expect("audit_references");

        let broken = findings
            .iter()
            .find(|f| f.rule_id == RULE_BROKEN_IMPORT)
            .expect("expected broken-import finding");
        assert_eq!(broken.severity, Severity::Error);
        assert_eq!(broken.line, 2);
        assert!(broken.file.ends_with("CLAUDE.md"));
        assert!(broken.message.contains("missing.md"));

        let circular = findings
            .iter()
            .find(|f| f.rule_id == RULE_CIRCULAR_IMPORT)
            .expect("expected circular-import finding");
        assert_eq!(circular.severity, Severity::Error);
        assert_eq!(circular.line, 1);
        assert!(circular.message.contains("circular @import"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn audit_references_validates_relative_links_and_root_fallback() {
        let root = make_temp_dir("relative_refs");
        fs::create_dir_all(root.join(".ai/rules")).expect("create .ai/rules");
        fs::write(root.join(".ai/HANDOFF.md"), "# Handoff\n").expect("write HANDOFF.md");
        fs::write(
            root.join(".ai/rules/rust.md"),
            "See `.ai/HANDOFF.md` and [web](https://rust-lang.org) and `#top`\n\
Missing [old](.ai/rules/frontend.md)\n",
        )
        .expect("write rust.md");

        let discovery = discover(&root).expect("discover");
        let findings = audit_references(&discovery, &root).expect("audit_references");

        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule_id, RULE_BROKEN_REFERENCE);
        assert_eq!(findings[0].severity, Severity::Warning);
        assert_eq!(findings[0].line, 2);
        assert!(findings[0].file.ends_with(".ai/rules/rust.md"));
        assert!(findings[0].message.contains(".ai/rules/frontend.md"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn audit_references_handles_non_utf8_and_skips_import_double_report() {
        let root = make_temp_dir("non_utf8_refs");
        let mut bytes = b"@missing.md\n".to_vec();
        bytes.extend_from_slice(&[0xff, 0xfe, 0x0a]);
        bytes.extend_from_slice(b"See [other](nope.md)\n");
        fs::write(root.join("AGENTS.md"), bytes).expect("write AGENTS.md");

        let discovery = discover(&root).expect("discover");
        let findings = audit_references(&discovery, &root).expect("audit_references");

        assert_eq!(
            findings
                .iter()
                .filter(|f| f.rule_id == RULE_BROKEN_IMPORT)
                .count(),
            1
        );
        let ref_finding = findings
            .iter()
            .find(|f| f.rule_id == RULE_BROKEN_REFERENCE)
            .expect("expected broken-reference finding");
        assert_eq!(ref_finding.line, 3);
        assert!(ref_finding.message.contains("nope.md"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn find_placeholders_detects_thai_todo_and_skips_code_and_links() {
        let content = "\
- Goal: [อธิบาย 1-2 บรรทัด]\r\n\
- Status: [TODO]\r\n\
- Owner: [TBD: assign owner]\r\n\
- Done [x] and Open [ ]\r\n\
- Valid link [guide](AGENTS.md)\r\n\
- Escaped example `[TODO]` and `[อธิบาย ...]`\r\n\
```md\r\n\
[TODO] inside fenced block\r\n\
[อธิบาย ...] inside fenced block\r\n\
```\r\n";

        let found = find_placeholders(content);
        assert_eq!(
            found,
            vec![
                (1, "[อธิบาย 1-2 บรรทัด]".to_string()),
                (2, "[TODO]".to_string()),
                (3, "[TBD: assign owner]".to_string()),
            ]
        );
    }

    #[test]
    fn audit_hygiene_detects_duplicate_lines_across_files_and_skips_fences() {
        let root = make_temp_dir("duplicate_lines");
        let shared = "Always keep changes surgical and run unit tests before finishing.";
        fs::write(
            root.join("AGENTS.md"),
            format!("# Agents\n{shared}\n```\nFenced duplicate line that should be ignored safely.\n```\n"),
        )
        .expect("write AGENTS.md");
        fs::write(
            root.join("CONTEXT.md"),
            format!("# Context\n{shared}\n```\nFenced duplicate line that should be ignored safely.\n```\n"),
        )
        .expect("write CONTEXT.md");

        let discovery = discover(&root).expect("discover");
        let findings = audit_hygiene(&discovery, &root).expect("audit_hygiene");

        let dupes: Vec<_> = findings
            .iter()
            .filter(|f| f.rule_id == RULE_DUPLICATE_LINE)
            .collect();
        assert_eq!(dupes.len(), 1);
        assert_eq!(dupes[0].severity, Severity::Warning);
        assert_eq!(dupes[0].line, 2);
        assert!(dupes[0].file.ends_with("CONTEXT.md"));
        assert!(dupes[0].message.contains("AGENTS.md:2"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn audit_hygiene_flags_stack_mismatch_warning_for_rust_only_repo() {
        let root = make_temp_dir("stack_mismatch");
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n")
            .expect("write Cargo.toml");
        fs::write(
            root.join("AGENTS.md"),
            "Run pnpm test in apps/web with Next.js\n```\npnpm dev\n```\n",
        )
        .expect("write AGENTS.md");

        let discovery = discover(&root).expect("discover");
        let findings = audit_hygiene(&discovery, &root).expect("audit_hygiene");
        let mismatches: Vec<_> = findings
            .iter()
            .filter(|f| f.rule_id == RULE_STACK_MISMATCH)
            .collect();
        assert_eq!(mismatches.len(), 3);
        assert!(mismatches.iter().all(|f| f.severity == Severity::Warning));
        assert!(mismatches.iter().all(|f| f.line == 1));

        // Adding package.json suppresses stack-mismatch warnings.
        fs::write(root.join("package.json"), "{}").expect("write package.json");
        let clean = audit_hygiene(&discovery, &root).expect("audit_hygiene with package.json");
        assert!(clean.iter().all(|f| f.rule_id != RULE_STACK_MISMATCH));

        let _ = fs::remove_dir_all(&root);
    }
}
