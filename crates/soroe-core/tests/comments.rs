#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

const SKIPPED_DIRECTORIES: [&str; 2] = ["target", ".git"];
const HASH_COMMENT_EXTENSIONS: [&str; 3] = ["toml", "yml", "yaml"];
const HASH_COMMENT_FILE_NAMES: [&str; 2] = ["CODEOWNERS", ".gitignore"];

fn rust_comment_lines(source: &str) -> Vec<usize> {
    let characters: Vec<char> = source.chars().collect();
    let at = |index: usize| characters.get(index).copied();
    let mut comment_lines = Vec::new();
    let mut line = 1;
    let mut index = 0;
    while let Some(character) = at(index) {
        match character {
            '\n' => {
                line += 1;
                index += 1;
            }
            '/' if at(index + 1) == Some('/') => {
                comment_lines.push(line);
                while at(index).is_some_and(|c| c != '\n') {
                    index += 1;
                }
            }
            '/' if at(index + 1) == Some('*') => {
                comment_lines.push(line);
                index = end_of_block_comment(&characters, index, &mut line);
            }
            '"' => index = end_of_string(&characters, index, &mut line),
            'r' if starts_a_token(&characters, index) => {
                index = match end_of_raw_string(&characters, index, &mut line) {
                    Some(end) => end,
                    None => index + 1,
                };
            }
            '\'' => index = end_of_character_or_lifetime(&characters, index),
            _ => index += 1,
        }
    }
    comment_lines
}

fn end_of_block_comment(characters: &[char], start: usize, line: &mut usize) -> usize {
    let mut depth = 0;
    let mut index = start;
    while index < characters.len() {
        let pair = (characters[index], characters.get(index + 1).copied());
        match pair {
            ('/', Some('*')) => {
                depth += 1;
                index += 2;
            }
            ('*', Some('/')) => {
                depth -= 1;
                index += 2;
                if depth == 0 {
                    break;
                }
            }
            ('\n', _) => {
                *line += 1;
                index += 1;
            }
            _ => index += 1,
        }
    }
    index
}

fn end_of_string(characters: &[char], opening_quote: usize, line: &mut usize) -> usize {
    let mut index = opening_quote + 1;
    while index < characters.len() {
        match characters[index] {
            '"' => return index + 1,
            '\\' => {
                if characters.get(index + 1) == Some(&'\n') {
                    *line += 1;
                }
                index += 2;
            }
            '\n' => {
                *line += 1;
                index += 1;
            }
            _ => index += 1,
        }
    }
    index
}

fn starts_a_token(characters: &[char], index: usize) -> bool {
    let is_identifier = |c: char| c.is_alphanumeric() || c == '_';
    let Some(previous) = index.checked_sub(1).map(|i| characters[i]) else {
        return true;
    };
    if !is_identifier(previous) {
        return true;
    }
    let is_string_prefix = previous == 'b' || previous == 'c';
    let before_prefix = index.checked_sub(2).map(|i| characters[i]);
    is_string_prefix && !before_prefix.is_some_and(is_identifier)
}

fn end_of_raw_string(characters: &[char], letter_r: usize, line: &mut usize) -> Option<usize> {
    let mut index = letter_r + 1;
    let mut hashes = 0;
    while characters.get(index) == Some(&'#') {
        hashes += 1;
        index += 1;
    }
    if characters.get(index) != Some(&'"') {
        return None;
    }
    index += 1;
    while index < characters.len() {
        if characters[index] == '\n' {
            *line += 1;
        }
        let closes = characters[index] == '"'
            && (1..=hashes).all(|offset| characters.get(index + offset) == Some(&'#'));
        if closes {
            return Some(index + 1 + hashes);
        }
        index += 1;
    }
    Some(index)
}

fn end_of_character_or_lifetime(characters: &[char], apostrophe: usize) -> usize {
    if characters.get(apostrophe + 1) == Some(&'\\') {
        let mut index = apostrophe + 3;
        while characters.get(index).is_some_and(|c| *c != '\'') {
            index += 1;
        }
        return index + 1;
    }
    if characters.get(apostrophe + 2) == Some(&'\'') {
        return apostrophe + 3;
    }
    apostrophe + 1
}

fn hash_comment_lines(source: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| has_hash_comment(line))
        .map(|(index, _)| index + 1)
        .collect()
}

fn has_hash_comment(line: &str) -> bool {
    let mut open_quote = None;
    let mut previous = ' ';
    for character in line.chars() {
        match open_quote {
            Some(quote) if character == quote => open_quote = None,
            Some(_) => {}
            None if character == '"' || character == '\'' => open_quote = Some(character),
            None if character == '#' && previous.is_whitespace() => return true,
            None => {}
        }
        previous = character;
    }
    false
}

fn comment_lines(path: &Path, source: &str) -> Vec<usize> {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if extension == "rs" {
        rust_comment_lines(source)
    } else if HASH_COMMENT_EXTENSIONS.contains(&extension)
        || HASH_COMMENT_FILE_NAMES.contains(&name)
    {
        hash_comment_lines(source)
    } else {
        Vec::new()
    }
}

fn files_under(directory: &Path, files: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if !SKIPPED_DIRECTORIES.contains(&name) {
                files_under(&path, files);
            }
        } else {
            files.push(path);
        }
    }
}

#[test]
fn the_repository_has_no_comment() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    files_under(&root, &mut files);
    assert!(files.iter().any(|path| path.ends_with("src/lib.rs")));

    let mut comments = Vec::new();
    for path in files {
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        let relative = path.strip_prefix(&root).unwrap();
        for line in comment_lines(&path, &source) {
            comments.push(format!("{}:{line}", relative.display()));
        }
    }
    assert!(
        comments.is_empty(),
        "comments are not allowed (D-0023):\n{}",
        comments.join("\n")
    );
}

#[test]
fn finds_line_comments_doc_comments_and_block_comments() {
    assert_eq!(rust_comment_lines("let a = 1; // why\n"), [1]);
    assert_eq!(rust_comment_lines("fn a() {}\n/// doc\nfn b() {}\n"), [2]);
    assert_eq!(rust_comment_lines("//! crate doc\n"), [1]);
    assert_eq!(rust_comment_lines("fn a() {}\n\n/* block\n */\n"), [3]);
    assert_eq!(rust_comment_lines("/* a /* nested */ b */ // c\n"), [1, 1]);
}

#[test]
fn does_not_take_text_inside_literals_for_a_comment() {
    for source in [
        "let url = \"https://example.org\";\n",
        "let glob = \"docs/**\";\n",
        "let escaped = \"a \\\" // b\";\n",
        "let raw = r\"a // b\";\n",
        "let raw = r#\"a \" // b\"#;\n",
        "let bytes = br#\"a // b\"#;\n",
        "let slash = '/'; let other = '/';\n",
        "let quote = '\"'; let division = a / b;\n",
        "let escaped = '\\''; let division = a / b;\n",
        "fn f<'a>(x: &'a str) -> &'a str { x }\n",
        "let r#type = 1;\n",
    ] {
        assert_eq!(rust_comment_lines(source), [], "{source}");
    }
}

#[test]
fn finds_a_comment_after_a_literal() {
    assert_eq!(rust_comment_lines("let a = \"x\"; // y\n"), [1]);
    assert_eq!(
        rust_comment_lines("let a = \"x\ny\";\nlet b = 'c'; // z\n"),
        [3]
    );
    assert_eq!(rust_comment_lines("let a = r#\"x\ny\"#;\n// z\n"), [3]);
}

#[test]
fn finds_hash_comments_in_configuration_files() {
    assert_eq!(hash_comment_lines("# top\nkey = 1\n"), [1]);
    assert_eq!(hash_comment_lines("key = 1 # trailing\n"), [1]);
    assert_eq!(
        hash_comment_lines("steps:\n  # indented\n  - run: ls\n"),
        [2]
    );
    assert_eq!(hash_comment_lines("key = \"a # b\"\nname: 'c # d'\n"), []);
    assert_eq!(hash_comment_lines("anchor: page#section\n"), []);
}

#[test]
fn only_looks_at_code_and_configuration() {
    assert_eq!(comment_lines(Path::new("a/b.rs"), "// x\n"), [1]);
    assert_eq!(comment_lines(Path::new("a/b.toml"), "# x\n"), [1]);
    assert_eq!(comment_lines(Path::new(".github/CODEOWNERS"), "# x\n"), [1]);
    assert_eq!(comment_lines(Path::new("docs/a.md"), "# Title\n"), []);
    assert_eq!(comment_lines(Path::new("Cargo.lock"), "# generated\n"), []);
}
