use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::discover::DiscoveryResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMetrics {
    pub path: PathBuf,
    pub bytes: usize,
    pub lines: usize,
    pub words: usize,
    pub estimated_tokens: usize,
    pub effective_tokens: usize,
    pub resolved_imports: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSummary {
    pub files: Vec<FileMetrics>,
    pub total_unique_tokens: usize,
}

/// Fast offline token heuristic supporting both ASCII and multibyte Unicode (e.g. Thai/CJK).
///
/// - Non-whitespace ASCII characters are weighted at ~4 chars/token.
/// - Non-whitespace non-ASCII characters are weighted at ~2 chars/token.
/// - Word count serves as a lower bound for short space-separated tokens.
pub fn estimate_tokens(text: &str) -> usize {
    if text.trim().is_empty() {
        return 0;
    }

    let mut ascii_chars = 0usize;
    let mut non_ascii_chars = 0usize;

    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if ch.is_ascii() {
            ascii_chars += 1;
        } else {
            non_ascii_chars += 1;
        }
    }

    let words = text.split_whitespace().count();
    let char_estimate = ascii_chars.div_ceil(4) + non_ascii_chars.div_ceil(2);
    char_estimate.max(words)
}

/// Measure raw metrics for a single file on disk.
/// Handles empty files, CRLF line endings, and non-UTF-8 bytes gracefully.
pub fn measure_file(path: &Path) -> io::Result<FileMetrics> {
    let raw_bytes = fs::read(path)?;
    let content = String::from_utf8_lossy(&raw_bytes);
    let lines = content.lines().count();
    let words = content.split_whitespace().count();
    let estimated_tokens = estimate_tokens(&content);

    Ok(FileMetrics {
        path: path.to_path_buf(),
        bytes: raw_bytes.len(),
        lines,
        words,
        estimated_tokens,
        effective_tokens: estimated_tokens,
        resolved_imports: Vec::new(),
    })
}

/// Measure metrics for all discovered files and their resolved `@include` imports.
/// Shared imports are included in each entrypoint's `effective_tokens` but counted only
/// once in `total_unique_tokens`.
pub fn measure_discovered(discovery: &DiscoveryResult) -> io::Result<TokenSummary> {
    let mut cache: HashMap<PathBuf, FileMetrics> = HashMap::new();
    let mut unique_keys: HashSet<PathBuf> = HashSet::new();
    let mut total_unique_tokens = 0usize;
    let mut files = Vec::with_capacity(discovery.files.len());

    for discovered in &discovery.files {
        let self_key = canonical_key(&discovered.path);
        let own = read_cached(&discovered.path, &self_key, &mut cache)?;

        if unique_keys.insert(self_key.clone()) {
            total_unique_tokens += own.estimated_tokens;
        }

        let mut seen_for_file = HashSet::new();
        seen_for_file.insert(self_key);
        let mut effective_tokens = own.estimated_tokens;

        for import_path in &discovered.resolved_imports {
            let import_key = canonical_key(import_path);
            if !seen_for_file.insert(import_key.clone()) {
                continue;
            }
            let imported = read_cached(import_path, &import_key, &mut cache)?;
            effective_tokens += imported.estimated_tokens;

            if unique_keys.insert(import_key) {
                total_unique_tokens += imported.estimated_tokens;
            }
        }

        files.push(FileMetrics {
            path: own.path,
            bytes: own.bytes,
            lines: own.lines,
            words: own.words,
            estimated_tokens: own.estimated_tokens,
            effective_tokens,
            resolved_imports: discovered.resolved_imports.clone(),
        });
    }

    Ok(TokenSummary {
        files,
        total_unique_tokens,
    })
}

fn read_cached(
    path: &Path,
    key: &Path,
    cache: &mut HashMap<PathBuf, FileMetrics>,
) -> io::Result<FileMetrics> {
    if let Some(metrics) = cache.get(key) {
        return Ok(metrics.clone());
    }
    let metrics = measure_file(path)?;
    cache.insert(key.to_path_buf(), metrics.clone());
    Ok(metrics)
}

fn canonical_key(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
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
            "rule_audit_tokens_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn empty_and_whitespace_return_zero() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("   \t\r\n  "), 0);
    }

    #[test]
    fn estimates_english_prose_and_short_words() {
        assert_eq!(estimate_tokens("a b c"), 3);
        let prose = "The quick brown fox jumps over the lazy dog.";
        let tokens = estimate_tokens(prose);
        assert!(
            (9..=12).contains(&tokens),
            "unexpected English token estimate: {tokens}"
        );
    }

    #[test]
    fn estimates_thai_and_multibyte_utf8() {
        let thai = "สวัสดีครับผมกำลังทดสอบระบบนับโทเค็นภาษาไทย";
        let word_count = thai.split_whitespace().count();
        let tokens = estimate_tokens(thai);
        assert_eq!(word_count, 1);
        assert!(
            tokens > 10,
            "Thai text should estimate well above whitespace word count, got {tokens}"
        );
    }

    #[test]
    fn estimates_fenced_code_blocks() {
        let code = "```rust\nfn main() {\n    println!(\"hello world\");\n}\n```\n";
        let tokens = estimate_tokens(code);
        assert!(
            tokens >= 8,
            "expected reasonable code estimate, got {tokens}"
        );
    }

    #[test]
    fn handles_crlf_line_endings_consistently() {
        let root = make_temp_dir("crlf");
        let lf = root.join("lf.md");
        let crlf = root.join("crlf.md");
        fs::write(&lf, "line one\nline two\nline three\n").expect("write lf");
        fs::write(&crlf, "line one\r\nline two\r\nline three\r\n").expect("write crlf");

        let m_lf = measure_file(&lf).expect("measure lf");
        let m_crlf = measure_file(&crlf).expect("measure crlf");

        assert_eq!(m_lf.lines, 3);
        assert_eq!(m_crlf.lines, 3);
        assert_eq!(m_lf.words, m_crlf.words);
        assert_eq!(m_lf.estimated_tokens, m_crlf.estimated_tokens);
        assert_eq!(m_crlf.bytes, m_lf.bytes + 3);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn handles_non_utf8_file_gracefully() {
        let root = make_temp_dir("non_utf8");
        let path = root.join("AGENTS.md");
        let mut bytes = b"hello world\n".to_vec();
        bytes.extend_from_slice(&[0xff, 0xfe, 0x0a]);
        fs::write(&path, &bytes).expect("write non-utf8");

        let metrics = measure_file(&path).expect("measure non-utf8");
        assert_eq!(metrics.bytes, bytes.len());
        assert_eq!(metrics.lines, 2);
        assert!(metrics.estimated_tokens >= 3);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn computes_effective_and_unique_tokens_without_double_counting() {
        let root = make_temp_dir("unique_vs_effective");
        let agents_text = "Always keep changes minimal and well tested.\n";
        let claude_text = "@AGENTS.md\nExtra Claude instruction.\n";
        let gemini_text = "@AGENTS.md\nExtra Gemini instruction.\n";

        fs::write(root.join("AGENTS.md"), agents_text).expect("write AGENTS.md");
        fs::write(root.join("CLAUDE.md"), claude_text).expect("write CLAUDE.md");
        fs::write(root.join("GEMINI.md"), gemini_text).expect("write GEMINI.md");

        let discovery = discover(&root).expect("discover");
        let summary = measure_discovered(&discovery).expect("measure_discovered");

        let agents_tokens = estimate_tokens(agents_text);
        let claude_tokens = estimate_tokens(claude_text);
        let gemini_tokens = estimate_tokens(gemini_text);

        let agents = summary
            .files
            .iter()
            .find(|f| f.path.ends_with("AGENTS.md"))
            .expect("AGENTS.md");
        let claude = summary
            .files
            .iter()
            .find(|f| f.path.ends_with("CLAUDE.md"))
            .expect("CLAUDE.md");
        let gemini = summary
            .files
            .iter()
            .find(|f| f.path.ends_with("GEMINI.md"))
            .expect("GEMINI.md");

        assert_eq!(agents.effective_tokens, agents_tokens);
        assert_eq!(claude.effective_tokens, claude_tokens + agents_tokens);
        assert_eq!(gemini.effective_tokens, gemini_tokens + agents_tokens);
        assert_eq!(
            summary.total_unique_tokens,
            agents_tokens + claude_tokens + gemini_tokens
        );

        let _ = fs::remove_dir_all(&root);
    }
}
