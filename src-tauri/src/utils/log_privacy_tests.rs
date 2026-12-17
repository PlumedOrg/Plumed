//! Guard for the logging rule (AGENTS.FORK.md section 7): user text (transcripts, clipboard,
//! dictionary, rule replacements...) is only logged at `trace!`. This test reads every Rust
//! source file and fails when a `debug!`, `info!`, `warn!` or `error!` call formats a variable
//! whose name says it holds such text, so a debug log level never writes dictated words.
//!
//! It is a name heuristic, not a proof: name variables after what they hold. A false positive
//! (a variable that never holds user text) is silenced with the comment `// log privacy: not
//! user text` on the line just above the macro.

use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Variable names that hold user text in this code base.
const NAMES: &str = "text|texts|transcript|transcripts|transcription|transcriptions|raw_text|\
    final_text|dictated|sentence|sentences|phrase|phrases|word|words|replacement|clipboard_text|\
    previous_clipboard|prompt";

const ALLOW_MARKER: &str = "log privacy: not user text";

static MACRO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:log::)?(debug|info|warn|error)!\(").unwrap());
static CAPTURE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\{{({NAMES})[}}:]")).unwrap());
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"\b({NAMES})\b")).unwrap());
/// What may follow a name without logging its content: a call, a macro, a path or a type
/// annotation (`(`, `!`, `:`), or a size (`text.len()`, `words.count()`...).
static HARMLESS_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\s*(?:[(!:]|\.\s*(?:len\(\)|is_empty\(\)|chars\(\)\.count\(\)|lines\(\)\.count\(\)|split_whitespace\(\)\.count\(\)|count\(\)))",
    )
    .unwrap()
});

/// The arguments of a macro call starting at `start` (just after its `(`), split into the code
/// (string literals replaced by `""`) and the contents of its string literals.
fn macro_arguments(source: &str, start: usize) -> (String, Vec<String>) {
    let bytes = source.as_bytes();
    let (mut code, mut literals) = (String::new(), Vec::new());
    let mut depth = 1;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let end = string_end(bytes, i + 1);
                literals.push(source[i + 1..end].to_string());
                code.push_str("\"\"");
                i = end + 1;
                continue;
            }
            b'r' if raw_string_hashes(bytes, i).is_some() => {
                let hashes = raw_string_hashes(bytes, i).unwrap_or(0);
                let open = i + 2 + hashes;
                let close = format!("\"{}", "#".repeat(hashes));
                let end = source[open..]
                    .find(&close)
                    .map_or(bytes.len(), |e| open + e);
                literals.push(source[open..end].to_string());
                code.push_str("\"\"");
                i = end + close.len();
                continue;
            }
            // A character literal such as '"' or ')' (a lifetime like 'a has no closing quote).
            b'\'' if bytes.get(i + 2) == Some(&b'\'') => {
                i += 3;
                continue;
            }
            b'\'' if bytes.get(i + 1) == Some(&b'\\') && bytes.get(i + 3) == Some(&b'\'') => {
                i += 4;
                continue;
            }
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        code.push(bytes[i] as char);
        i += 1;
    }
    (code, literals)
}

/// Index of the closing quote of a plain string literal whose content starts at `i`.
fn string_end(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i] != b'"' {
        i += if bytes[i] == b'\\' { 2 } else { 1 };
    }
    i
}

/// Number of `#` of a raw string literal starting at `i` (`r"`, `r#"`...), if one starts there.
fn raw_string_hashes(bytes: &[u8], i: usize) -> Option<usize> {
    if i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
        return None;
    }
    let hashes = bytes[i + 1..].iter().take_while(|&&b| b == b'#').count();
    (bytes.get(i + 1 + hashes) == Some(&b'"')).then_some(hashes)
}

/// `(line, macro, suspicious names)` for each non-trace log call formatting user text.
fn findings(source: &str) -> Vec<(usize, String, Vec<String>)> {
    let lines: Vec<&str> = source.lines().collect();
    let mut found = Vec::new();
    for call in MACRO.captures_iter(source) {
        let whole = call.get(0).expect("match");
        let line = source[..whole.start()].matches('\n').count();
        if line > 0 && lines[line - 1].contains(ALLOW_MARKER) {
            continue;
        }
        let (code, literals) = macro_arguments(source, whole.end());
        let mut names: Vec<String> = literals
            .iter()
            .flat_map(|literal| CAPTURE.captures_iter(literal).map(|c| c[1].to_string()))
            .collect();
        for name in NAME.find_iter(&code) {
            if !HARMLESS_AFTER.is_match(&code[name.end()..]) {
                names.push(name.as_str().to_string());
            }
        }
        if !names.is_empty() {
            found.push((line + 1, call[1].to_string(), names));
        }
    }
    found
}

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("readable source folder") {
        let path = entry.expect("readable entry").path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
}

#[test]
fn no_user_text_is_logged_above_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    assert!(files.len() > 50, "the source walk found too few files");
    let this_file = Path::new(file!()).file_name().expect("file name");
    let mut problems = Vec::new();
    for file in files.iter().filter(|f| f.file_name() != Some(this_file)) {
        let source = std::fs::read_to_string(file).expect("readable source file");
        for (line, level, names) in findings(&source) {
            let shown = file.strip_prefix(&root).unwrap_or(file).display();
            problems.push(format!("src/{shown}:{line} {level}! logs {names:?}"));
        }
    }
    assert!(
        problems.is_empty(),
        "user text may only be logged at trace! (move it to a trace! line, or add \
         `// {ALLOW_MARKER}` above a false positive):\n{}",
        problems.join("\n")
    );
}

#[test]
fn flags_text_in_captures_and_arguments() {
    let source = r#"
info!("Pasted {text}");
debug!("Rule {:?} matched", rule.replacement);
warn!("Words: {}", words.join(" "));
log::error!("Prompt {prompt:?}");
trace!("Fine at trace: {text}");
"#;
    let lines: Vec<usize> = findings(source).iter().map(|f| f.0).collect();
    assert_eq!(lines, vec![2, 3, 4, 5]);
}

#[test]
fn ignores_sizes_calls_literals_and_marked_lines() {
    let source = r##"
info!("Pasted {} chars", text.chars().count());
info!("{} words", words.len());
debug!("Empty: {}", text.is_empty());
info!("Building the word list from {path:?}");
info!("Rule {}", replacement_count(x));
warn!("quote {}", '"');
// log privacy: not user text
debug!("Prompt kind {prompt}");
info!("Raw {}", r#"text ( "#);
"##;
    assert_eq!(findings(source), vec![]);
}
