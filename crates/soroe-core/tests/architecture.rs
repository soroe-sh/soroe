#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Layer {
    directory: &'static str,
    decisions: &'static str,
    must_not_name: &'static [&'static str],
    must_not_use: &'static [&'static str],
}

const DOMAIN: Layer = Layer {
    directory: "crates/soroe-core/src/domain",
    decisions: "D-0027",
    must_not_name: &[
        "application::",
        "crate::application",
        "infrastructure::",
        "crate::infrastructure",
        "std::{",
        "std as ",
        "extern crate",
        "std::*",
        "soroe_core::*",
        "std::path",
        "std::fs",
        "std::io",
        "std::env",
        "std::process",
        "std::net",
        "std::os",
        "r#",
        "include!",
        "#[path",
    ],
    must_not_use: &[],
};

const APPLICATION: Layer = Layer {
    directory: "crates/soroe-core/src/application",
    decisions: "D-0027",
    must_not_name: &[
        "infrastructure::",
        "crate::infrastructure",
        "std::{",
        "std as ",
        "extern crate",
        "std::*",
        "soroe_core::*",
        "std::fs",
        "std::io",
        "std::env",
        "std::process",
        "std::net",
        "std::os",
        "r#",
        "include!",
        "#[path",
    ],
    must_not_use: &[],
};

const SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT: Layer = Layer {
    directory: "crates/soroe-cli/src",
    decisions: "D-0009, D-0027",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std as ",
        "extern crate",
        "std::*",
        "soroe_core::*",
        "std::fs",
        "std::net",
        "std::os",
        "r#",
        "include!",
        "#[path",
    ],
    must_not_use: &[],
};

const COMPOSITION_ROOT: &str = "crates/soroe-cli/src/main.rs";

const SURFACE_WITHOUT_A_COMPOSITION_ROOT: Layer = Layer {
    directory: "crates/soroe-mcp/src",
    decisions: "D-0009, D-0027",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std as ",
        "extern crate",
        "std::*",
        "soroe_core::*",
        "std::fs",
        "std::net",
        "std::env",
        "std::process",
        "std::os",
        "::r#",
        "r#std",
        "r#soroe_core",
        "include!",
        "#[path",
    ],
    must_not_use: &[],
};

const LOCAL_PAGE: Layer = Layer {
    directory: "crates/soroe-ui/src",
    decisions: "D-0009, D-0027, D-0039",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std as ",
        "extern crate",
        "std::*",
        "soroe_core::*",
        "std::fs",
        "std::path",
        "std::env",
        "std::process",
        "File::",
        "std::os",
        "r#",
        "include!",
        "#[path",
    ],
    must_not_use: &[],
};

const HARNESS_HOOKS: Layer = Layer {
    directory: "crates/soroe-hooks/src",
    decisions: "D-0009, D-0027, D-0040",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std as ",
        "extern crate",
        "std::*",
        "soroe_core::*",
        "std::fs",
        "std::path",
        "std::io",
        "std::net",
        "std::env",
        "std::process",
        "File::",
        "std::os",
        "::r#",
        "r#std",
        "r#soroe_core",
        "include!",
        "#[path",
    ],
    must_not_use: &[
        "infrastructure",
        "print",
        "println",
        "eprint",
        "eprintln",
        "dbg",
    ],
};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files_under(directory: &Path, files: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files_under(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

fn names_it_must_not(source: &str, layer: &Layer) -> Vec<String> {
    let mut breaches: Vec<String> = source
        .lines()
        .enumerate()
        .flat_map(|(index, line)| {
            layer
                .must_not_name
                .iter()
                .filter(move |forbidden| line.contains(**forbidden))
                .map(move |forbidden| format!("line {}: {forbidden}", index + 1))
        })
        .collect();
    for word in identifiers_outside_literals(source) {
        if layer.must_not_use.contains(&word.name.as_str()) {
            let bang = if word.called { "!" } else { "" };
            breaches.push(format!("line {}: {}{bang}", word.line, word.name));
        }
    }
    breaches
}

struct Word {
    line: usize,
    name: String,
    called: bool,
}

fn is_identifier_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_identifier_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn identifiers_outside_literals(source: &str) -> Vec<Word> {
    let chars: Vec<char> = source.chars().collect();
    let mut words = Vec::new();
    let mut line = 1;
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c == '\n' {
            line += 1;
            at += 1;
        } else if c == '"' {
            at = after_string(&chars, at + 1, &mut line);
        } else if c == '\'' {
            at = after_quote(&chars, at);
        } else if is_identifier_start(c) {
            let start = at;
            while at < chars.len() && is_identifier_part(chars[at]) {
                at += 1;
            }
            let name: String = chars[start..at].iter().collect();
            let next = chars.get(at).copied();
            if (name == "r" || name == "br") && matches!(next, Some('"') | Some('#')) {
                let mut hashes = 0;
                while chars.get(at + hashes) == Some(&'#') {
                    hashes += 1;
                }
                if chars.get(at + hashes) == Some(&'"') {
                    at = after_raw_string(&chars, at + hashes + 1, hashes, &mut line);
                    continue;
                }
                at += hashes;
                continue;
            }
            if name == "b" && next == Some('"') {
                continue;
            }
            let mut ahead = at;
            while chars.get(ahead).is_some_and(|c| *c == ' ' || *c == '\t') {
                ahead += 1;
            }
            let called = chars.get(ahead) == Some(&'!') && chars.get(ahead + 1) != Some(&'=');
            words.push(Word { line, name, called });
        } else if c.is_ascii_digit() {
            while at < chars.len() && is_identifier_part(chars[at]) {
                at += 1;
            }
        } else {
            at += 1;
        }
    }
    words
}

fn after_string(chars: &[char], mut at: usize, line: &mut usize) -> usize {
    while at < chars.len() {
        match chars[at] {
            '\\' => {
                if chars.get(at + 1) == Some(&'\n') {
                    *line += 1;
                }
                at += 2;
            }
            '"' => return at + 1,
            '\n' => {
                *line += 1;
                at += 1;
            }
            _ => at += 1,
        }
    }
    at
}

fn after_raw_string(chars: &[char], mut at: usize, hashes: usize, line: &mut usize) -> usize {
    while at < chars.len() {
        if chars[at] == '"' && (1..=hashes).all(|offset| chars.get(at + offset) == Some(&'#')) {
            return at + 1 + hashes;
        }
        if chars[at] == '\n' {
            *line += 1;
        }
        at += 1;
    }
    at
}

fn after_quote(chars: &[char], at: usize) -> usize {
    if chars.get(at + 1) == Some(&'\\') {
        let mut end = at + 3;
        while end < chars.len() && chars[end] != '\'' {
            end += 1;
        }
        return end + 1;
    }
    if chars.get(at + 2) == Some(&'\'') {
        return at + 3;
    }
    at + 1
}

fn breaches_of(layer: &Layer, exempt: Option<&str>) -> Vec<String> {
    let root = repository();
    let mut files = Vec::new();
    rust_files_under(&root.join(layer.directory), &mut files);
    assert!(!files.is_empty(), "{} holds no Rust file", layer.directory);
    let mut breaches = Vec::new();
    for file in files {
        let relative = file.strip_prefix(&root).unwrap().display().to_string();
        if exempt == Some(relative.as_str()) {
            continue;
        }
        let source = fs::read_to_string(&file).unwrap();
        for breach in names_it_must_not(&source, layer) {
            breaches.push(format!("{relative}, {breach}"));
        }
    }
    breaches
}

fn assert_respected(layer: &Layer, exempt: Option<&str>) {
    let breaches = breaches_of(layer, exempt);
    assert!(
        breaches.is_empty(),
        "{} reaches outwards ({}):\n{}",
        layer.directory,
        layer.decisions,
        breaches.join("\n")
    );
}

#[test]
fn the_domain_depends_on_nothing_but_itself() {
    assert_respected(&DOMAIN, None);
}

#[test]
fn the_application_depends_on_the_domain_and_its_own_ports() {
    assert_respected(&APPLICATION, None);
}

#[test]
fn a_surface_reaches_the_infrastructure_only_where_it_wires_things_together() {
    assert_respected(
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        Some(COMPOSITION_ROOT),
    );
}

#[test]
fn the_mcp_server_reaches_knowledge_only_through_the_application() {
    assert_respected(&SURFACE_WITHOUT_A_COMPOSITION_ROOT, None);
}

#[test]
fn the_local_page_reaches_knowledge_only_through_the_application() {
    assert_respected(&LOCAL_PAGE, None);
}

#[test]
fn the_harness_hooks_reach_knowledge_only_through_the_application_and_do_no_input_or_output() {
    assert_respected(&HARNESS_HOOKS, None);
}

#[test]
fn the_core_depends_on_the_standard_library_only() {
    let output = Command::new(env!("CARGO"))
        .current_dir(repository())
        .args([
            "tree",
            "--package",
            "soroe-core",
            "--edges",
            "normal,build,dev",
            "--prefix",
            "none",
            "--target",
            "all",
            "--offline",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "cargo could not resolve soroe-core, so it cannot be shown to depend on the standard library only (D-0036):\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tree = String::from_utf8_lossy(&output.stdout);
    let dependencies: Vec<&str> = tree
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| !line.starts_with("soroe-core "))
        .collect();
    assert!(
        dependencies.is_empty(),
        "soroe-core depends on more than the standard library (D-0036): {}",
        dependencies.join(", ")
    );
}

#[test]
fn a_forbidden_name_is_found_with_its_line() {
    let source = "use std::fmt;\nuse std::fs;\nuse crate::infrastructure::KnowledgeFiles;\n";
    assert_eq!(
        names_it_must_not(source, &DOMAIN),
        [
            "line 2: std::fs",
            "line 3: infrastructure::",
            "line 3: crate::infrastructure"
        ]
    );
}

#[test]
fn a_grouped_import_cannot_hide_a_forbidden_name() {
    assert_eq!(
        names_it_must_not("use std::{fmt, fs};\n", &DOMAIN),
        ["line 1: std::{"]
    );
}

#[test]
fn a_renamed_standard_library_cannot_hide_a_forbidden_name() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not(
                "use std as standard;\nextern crate std as base;\nfn f() { standard::fs::read(\"x\"); }\n",
                layer
            ),
            ["line 1: std as ", "line 2: std as ", "line 2: extern crate"],
            "{}",
            layer.directory
        );
    }
}

#[test]
fn an_allowed_import_is_left_alone() {
    assert_eq!(
        names_it_must_not("use std::collections::{BTreeMap, BTreeSet};\n", &DOMAIN),
        Vec::<String>::new()
    );
}

#[test]
fn the_operating_system_extensions_of_the_standard_library_are_refused() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not(
                "fn f() { std::os::unix::fs::symlink(\"a\", \"b\").ok(); }\n",
                layer
            ),
            ["line 1: std::os"],
            "{}",
            layer.directory
        );
    }
}

#[test]
fn a_raw_identifier_cannot_hide_a_forbidden_name() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &LOCAL_PAGE,
    ] {
        assert_eq!(
            names_it_must_not("fn f() { std::r#fs::read(\"x\"); }\n", layer),
            ["line 1: r#"],
            "{}",
            layer.directory
        );
    }
    for (layer, expected) in [
        (
            &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
            &["line 1: ::r#", "line 1: r#std"][..],
        ),
        (
            &HARNESS_HOOKS,
            &["line 1: std::io", "line 1: ::r#", "line 1: r#std"][..],
        ),
    ] {
        assert_eq!(
            names_it_must_not(
                "fn f() { std::r#fs::read(\"x\"); r#std::io::stdin(); }\n",
                layer
            ),
            expected,
            "{}",
            layer.directory
        );
    }
}

#[test]
fn an_included_file_cannot_hide_a_forbidden_name() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not("include!(\"hidden.rs\");\n", layer),
            ["line 1: include!"],
            "{}",
            layer.directory
        );
    }
}

#[test]
fn a_module_loaded_from_another_path_is_refused() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not("#[path = \"hidden.rs\"]\nmod hidden;\n", layer),
            ["line 1: #[path"],
            "{}",
            layer.directory
        );
    }
}

#[test]
fn a_glob_import_of_the_standard_library_or_the_core_is_refused_everywhere() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not("use std::*;\nuse ::soroe_core::*;\n", layer),
            ["line 1: std::*", "line 2: soroe_core::*"],
            "{}",
            layer.directory
        );
        assert_eq!(
            names_it_must_not("use super::*;\nuse std::collections::*;\n", layer),
            Vec::<String>::new(),
            "{}",
            layer.directory
        );
    }
}

#[test]
fn the_harness_hooks_do_no_input_or_output_and_name_no_infrastructure_at_all() {
    let source = "use soroe_core::*;\nuse self::infrastructure as infra;\nuse std::*;\nfn f() {\n    let _ = fs::read_to_string(\"x\");\n    let _ = io::stdin();\n    println!(\"x\");\n    eprint !(\"y\");\n    dbg!(1);\n    print!(\"z\");\n    eprintln!(\"w\");\n    let _ = std::io::stdout();\n}\n";
    assert_eq!(
        names_it_must_not(source, &HARNESS_HOOKS),
        [
            "line 1: soroe_core::*",
            "line 3: std::*",
            "line 12: std::io",
            "line 2: infrastructure",
            "line 7: println!",
            "line 8: eprint!",
            "line 9: dbg!",
            "line 10: print!",
            "line 11: eprintln!",
        ]
    );
}

#[test]
fn a_printing_macro_is_refused_in_the_harness_hooks_even_renamed_or_uncalled() {
    let source = "use std::println as say;\nuse std::{eprint as quiet};\nfn f() { say!(\"x\"); }\nconst P: fn() = || { let print = 1; let _ = print; };\n";
    assert_eq!(
        names_it_must_not(source, &HARNESS_HOOKS),
        [
            "line 2: std::{",
            "line 1: println",
            "line 2: eprint",
            "line 4: print",
            "line 4: print",
        ]
    );
}

#[test]
fn words_in_strings_and_longer_identifiers_are_not_breaches() {
    let source = concat!(
        "fn f() {\n",
        "    let infrastructure_free = \"println!(x) and self::infrastructure\";\n",
        "    let raw = r#\"dbg!(1) \"infrastructure\" print!\"#;\n",
        "    let quote = '\"'; let text = \"eprintln!\";\n",
        "    let escaped = \"a \\\" println! b\";\n",
        "    my_println!(\"x\"); sprint!(); let n = 3; let d = n != 2;\n",
        "    let printed = format!(\"{}\", 'x'); let tick = b'!';\n",
        "    fn g<'a>(s: &'a str) -> &'a str { s }\n",
        "}\n",
    );
    assert_eq!(
        names_it_must_not(source, &HARNESS_HOOKS),
        Vec::<String>::new()
    );
}
