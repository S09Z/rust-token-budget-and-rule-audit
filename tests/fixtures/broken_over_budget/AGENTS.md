# Over-budget AGENTS

1. Keep functions small and focused.
2. Write unit tests for edge cases.
3. Avoid unnecessary dependencies.
4. Return typed errors from library code.
5. Keep stdout clean for structured output.
6. Emit diagnostics to stderr only.
7. Handle CRLF line endings cleanly.
8. Handle non-UTF-8 files without panicking.
9. Sort discovered paths deterministically.
10. Document public structs and functions.
11. Keep CLI flags consistent with `--help`.
12. Validate user thresholds at startup.
13. Exit 0 when no errors are found.
14. Exit 1 when audit errors exist.
15. Exit 2 on invalid CLI arguments.
16. Never mutate audited target files.
17. Run offline without network calls.
18. Skip `.git` and `target` directories.
19. Avoid double-counting shared imports.
20. Detect circular `@include` chains safely.
21. Flag broken `@import` directives.
22. Flag dangling relative markdown links.
23. Ignore external HTTP and HTTPS URLs.
24. Ignore anchor-only links in markdown.
25. Ignore glob placeholders in examples.
26. Detect unfilled template placeholders.
27. Skip placeholders inside fenced blocks.
28. Detect duplicate lines across files.
29. Flag JS stack references in Rust repos.
30. Format output as a compact table.
31. Support `--format json` for CI usage.
32. Support `--strict` to fail on warnings.
33. Keep error messages concise and clear.
34. Check boundary values under, equal, over.
35. Verify formatting with `cargo fmt`.
36. Verify lints with `cargo clippy`.
37. Verify tests with `cargo test`.
38. Prefer pure `std` over heavy crates.
39. Avoid premature trait hierarchies.
40. Keep each module single-purpose.
41. Separate parsing from filesystem I/O.
42. Keep functions shallow and readable.
43. Use early returns on invalid input.
44. Avoid `unwrap()` in production code.
45. Avoid `expect()` in production code.
46. Preserve existing comments when editing.
47. Keep diff surface surgical and small.
48. Use relative paths in reports cleanly.
49. Escape JSON strings according to RFC 8259.
50. Include file line numbers in findings.
51. Group findings deterministically by file.
52. Order findings by line and rule ID.
53. Count bytes, lines, words, and tokens.
54. Handle empty files without errors.
55. Handle whitespace-only files cleanly.
56. Handle Thai and Unicode text accurately.
57. Use `div_ceil` for integer rounding.
58. Keep constants named in `SCREAMING_SNAKE`.
59. Keep rule IDs in `kebab-case`.
60. Keep helper functions private by default.
61. Expose only minimal public APIs.
62. Avoid duplicate fence-scanning logic.
63. Clean up temporary test directories.
64. Test single-file and directory targets.
65. Test `=` flag syntax as well as spaces.
66. Test `--help` and `--version` flags.
67. Test zero and negative threshold errors.
68. Test unknown CLI flags and extra args.
69. Test missing target path errors.
70. Test self-import cycles cleanly.
71. Test multi-hop import cycles cleanly.
72. Test non-UTF-8 byte sequences safely.
73. Test root-relative markdown link fallback.
74. Test checkbox `[ ]` and `[x]` skipping.
75. Test inline code span skipping.
76. Test stacked PR workflows cleanly.
77. Keep `PLAN.md` updated per task.
78. Keep `.ai/HANDOFF.md` concise.
79. Never read `.env*` or ignore files.
80. Review every diff before committing.
81. Exceeding 80 lines triggers `max-lines`.
