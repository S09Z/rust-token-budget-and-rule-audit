use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

pub const DEFAULT_RULE_FILES: &[&str] = &[
    "AGENTS.md",
    "CLAUDE.md",
    "GEMINI.md",
    "CONTEXT.md",
    "DESIGN.md",
];

pub const IGNORED_DIRS: &[&str] = &[".git", "target", "node_modules", ".next", "dist"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDirective {
    pub line: usize,
    pub raw_target: String,
    pub resolved_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircularImport {
    pub from: PathBuf,
    pub target: PathBuf,
    pub line: usize,
    pub chain: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredFile {
    pub path: PathBuf,
    pub imports: Vec<ImportDirective>,
    pub resolved_imports: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryResult {
    pub files: Vec<DiscoveredFile>,
    pub cycles: Vec<CircularImport>,
}

pub fn is_ignored_dir(name: &str) -> bool {
    IGNORED_DIRS.contains(&name)
}

pub fn is_default_rule_file(rel_path: &Path) -> bool {
    let Some(file_name) = rel_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };

    if DEFAULT_RULE_FILES.contains(&file_name) {
        return true;
    }

    // Match `.ai/rules/*.md` anywhere relative to root.
    if rel_path.extension().and_then(|ext| ext.to_str()) == Some("md") {
        let components: Vec<&str> = rel_path
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => s.to_str(),
                _ => None,
            })
            .collect();
        if components.len() >= 3
            && components[components.len() - 3] == ".ai"
            && components[components.len() - 2] == "rules"
        {
            return true;
        }
    }

    false
}

/// Parse `@path/to/file.md` import directives outside fenced code blocks.
/// Returns `(1-based line number, raw target path)` pairs.
pub fn parse_imports(content: &str) -> Vec<(usize, String)> {
    let mut imports = Vec::new();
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

        if let Some(rest) = trimmed.strip_prefix('@') {
            let target = rest.split_whitespace().next().unwrap_or("");
            if !target.is_empty() && (target.ends_with(".md") || target.contains('/')) {
                imports.push((idx + 1, target.to_string()));
            }
        }
    }

    imports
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

pub fn discover(target: &Path) -> io::Result<DiscoveryResult> {
    let mut paths = Vec::new();

    if target.is_file() {
        paths.push(target.to_path_buf());
    } else if target.is_dir() {
        collect_rule_files(target, target, &mut paths)?;
    } else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("path is not a file or directory: {}", target.display()),
        ));
    }

    paths.sort();
    paths.dedup();

    let mut files = Vec::with_capacity(paths.len());
    let mut cycles = Vec::new();
    let mut seen_cycles = HashSet::new();

    for path in &paths {
        let imports = read_import_directives(path)?;
        let mut stack = vec![canonical_key(path)];
        let mut display_stack = vec![path.clone()];
        let mut resolved_set = Vec::new();
        let mut visited_resolved = HashSet::new();

        resolve_transitive_imports(
            path,
            &imports,
            &mut stack,
            &mut display_stack,
            &mut visited_resolved,
            &mut resolved_set,
            &mut cycles,
            &mut seen_cycles,
        )?;

        files.push(DiscoveredFile {
            path: path.clone(),
            imports,
            resolved_imports: resolved_set,
        });
    }

    Ok(DiscoveryResult { files, cycles })
}

fn collect_rule_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let path = entry.path();
        let file_type = entry.file_type()?;

        if file_type.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && is_ignored_dir(name)
            {
                continue;
            }
            let rel_dir = path.strip_prefix(root).unwrap_or(&path);
            if is_skipped_rel_dir(rel_dir) {
                continue;
            }
            collect_rule_files(root, &path, out)?;
        } else if file_type.is_file() {
            let rel_path = path.strip_prefix(root).unwrap_or(&path);
            if is_default_rule_file(rel_path) {
                out.push(path);
            }
        }
    }

    Ok(())
}

fn is_skipped_rel_dir(rel_dir: &Path) -> bool {
    let parts: Vec<&str> = rel_dir
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    parts == ["tests", "fixtures"]
}

fn read_import_directives(path: &Path) -> io::Result<Vec<ImportDirective>> {
    let bytes = fs::read(path)?;
    let content = String::from_utf8_lossy(&bytes);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));

    let directives = parse_imports(&content)
        .into_iter()
        .map(|(line, raw_target)| {
            let candidate = parent.join(&raw_target);
            let resolved_path = if candidate.is_file() {
                Some(candidate)
            } else {
                None
            };
            ImportDirective {
                line,
                raw_target,
                resolved_path,
            }
        })
        .collect();

    Ok(directives)
}

#[allow(clippy::too_many_arguments)]
fn resolve_transitive_imports(
    current: &Path,
    imports: &[ImportDirective],
    stack: &mut Vec<PathBuf>,
    display_stack: &mut Vec<PathBuf>,
    visited_resolved: &mut HashSet<PathBuf>,
    resolved_out: &mut Vec<PathBuf>,
    cycles: &mut Vec<CircularImport>,
    seen_cycles: &mut HashSet<(PathBuf, PathBuf)>,
) -> io::Result<()> {
    for directive in imports {
        let Some(target) = &directive.resolved_path else {
            continue;
        };

        let target_key = canonical_key(target);
        if let Some(pos) = stack.iter().position(|p| p == &target_key) {
            let mut chain: Vec<PathBuf> = display_stack[pos..].to_vec();
            chain.push(target.clone());
            let cycle_key = (canonical_key(current), target_key);
            if seen_cycles.insert(cycle_key) {
                cycles.push(CircularImport {
                    from: current.to_path_buf(),
                    target: target.clone(),
                    line: directive.line,
                    chain,
                });
            }
            continue;
        }

        if visited_resolved.insert(target_key.clone()) {
            resolved_out.push(target.clone());
        }

        let child_imports = read_import_directives(target)?;
        stack.push(target_key);
        display_stack.push(target.clone());

        resolve_transitive_imports(
            target,
            &child_imports,
            stack,
            display_stack,
            visited_resolved,
            resolved_out,
            cycles,
            seen_cycles,
        )?;

        stack.pop();
        display_stack.pop();
    }

    Ok(())
}

fn canonical_key(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "rule_audit_discover_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(path, content).expect("write test file");
    }

    #[test]
    fn parses_imports_and_ignores_code_blocks_and_annotations() {
        let content = "\
@AGENTS.md\r\n\
@path/to/extra.md\r\n\
@deprecated\r\n\
Some prose with @AGENTS.md inline\r\n\
```md\r\n\
@ignored_in_fence.md\r\n\
```\r\n\
@after_fence.md\r\n";

        let imports = parse_imports(content);
        assert_eq!(
            imports,
            vec![
                (1, "AGENTS.md".to_string()),
                (2, "path/to/extra.md".to_string()),
                (8, "after_fence.md".to_string()),
            ]
        );
    }

    #[test]
    fn discovers_default_targets_and_skips_ignored_dirs() {
        let root = make_temp_dir("default_and_ignore");
        write_file(&root.join("AGENTS.md"), "# Agents\n");
        write_file(&root.join("CLAUDE.md"), "@AGENTS.md\n");
        write_file(&root.join("GEMINI.md"), "@AGENTS.md\n");
        write_file(&root.join("CONTEXT.md"), "# Context\n");
        write_file(&root.join("DESIGN.md"), "# Design\n");
        write_file(&root.join(".ai/rules/rust.md"), "# Rust rules\n");
        write_file(&root.join(".ai/HANDOFF.md"), "# Not a target\n");
        write_file(&root.join("README.md"), "# Not a target\n");

        for ignored in IGNORED_DIRS {
            write_file(&root.join(ignored).join("AGENTS.md"), "# Ignored\n");
        }

        let result = discover(&root).expect("discover should succeed");
        let rel_names: Vec<String> = result
            .files
            .iter()
            .map(|f| {
                f.path
                    .strip_prefix(&root)
                    .expect("strip prefix")
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();

        assert_eq!(
            rel_names,
            vec![
                ".ai/rules/rust.md",
                "AGENTS.md",
                "CLAUDE.md",
                "CONTEXT.md",
                "DESIGN.md",
                "GEMINI.md",
            ]
        );
        assert!(result.cycles.is_empty());

        let claude = result
            .files
            .iter()
            .find(|f| f.path.ends_with("CLAUDE.md"))
            .expect("CLAUDE.md present");
        assert_eq!(claude.imports.len(), 1);
        assert_eq!(claude.resolved_imports.len(), 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_circular_imports_without_looping() {
        let root = make_temp_dir("circular");
        write_file(&root.join("CLAUDE.md"), "@AGENTS.md\n");
        write_file(&root.join("AGENTS.md"), "@CLAUDE.md\n");

        let result = discover(&root).expect("circular discovery should not fail");
        assert!(!result.cycles.is_empty(), "expected cycle to be detected");
        assert!(
            result
                .cycles
                .iter()
                .any(|c| c.chain.len() == 3 && c.chain[0].ends_with("AGENTS.md"))
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_self_import_cycle() {
        let root = make_temp_dir("self_cycle");
        write_file(&root.join("AGENTS.md"), "@AGENTS.md\n");

        let result = discover(&root).expect("self-cycle discovery should not fail");
        assert_eq!(result.cycles.len(), 1);
        assert_eq!(result.cycles[0].line, 1);
        assert_eq!(result.cycles[0].chain.len(), 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn handles_missing_import_and_non_utf8_gracefully() {
        let root = make_temp_dir("missing_and_non_utf8");
        let agents = root.join("AGENTS.md");
        let mut bytes = b"@missing.md\n".to_vec();
        bytes.extend_from_slice(&[0xff, 0xfe, 0x0a]);
        fs::write(&agents, bytes).expect("write non-utf8 file");

        let result = discover(&agents).expect("single-file discover should succeed");
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].imports.len(), 1);
        assert_eq!(result.files[0].imports[0].raw_target, "missing.md");
        assert!(result.files[0].imports[0].resolved_path.is_none());
        assert!(result.cycles.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn skips_tests_fixtures_from_repo_root_but_audits_explicit_fixture_target() {
        let root = make_temp_dir("skip_fixtures");
        write_file(&root.join("AGENTS.md"), "# Root\n");
        write_file(
            &root.join("tests/fixtures/broken/AGENTS.md"),
            "@missing.md\n",
        );

        let from_root = discover(&root).expect("discover root");
        assert_eq!(from_root.files.len(), 1);
        assert_eq!(from_root.files[0].path, root.join("AGENTS.md"));

        let explicit = discover(&root.join("tests/fixtures/broken")).expect("discover fixture");
        assert_eq!(explicit.files.len(), 1);
        assert!(
            explicit.files[0]
                .path
                .ends_with("tests/fixtures/broken/AGENTS.md")
        );

        let _ = fs::remove_dir_all(&root);
    }
}
