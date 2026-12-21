#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

struct Layer {
    directory: &'static str,
    decisions: &'static str,
    must_not_name: &'static [&'static str],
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
        "std::path",
        "std::fs",
        "std::io",
        "std::env",
        "std::process",
        "std::net",
    ],
};

const APPLICATION: Layer = Layer {
    directory: "crates/soroe-core/src/application",
    decisions: "D-0027",
    must_not_name: &[
        "infrastructure::",
        "crate::infrastructure",
        "std::{",
        "std::fs",
        "std::io",
        "std::env",
        "std::process",
        "std::net",
    ],
};

const SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT: Layer = Layer {
    directory: "crates/soroe-cli/src",
    decisions: "D-0009, D-0027",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std::fs",
        "std::net",
    ],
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
        "std::fs",
        "std::net",
        "std::env",
        "std::process",
    ],
};

const CORE_MANIFEST: &str = "crates/soroe-core/Cargo.toml";
const DEPENDENCY_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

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
    source
        .lines()
        .enumerate()
        .flat_map(|(index, line)| {
            layer
                .must_not_name
                .iter()
                .filter(move |forbidden| line.contains(**forbidden))
                .map(move |forbidden| format!("line {}: {forbidden}", index + 1))
        })
        .collect()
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

fn key_segments(key: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for character in key.chars() {
        match (quote, character) {
            (Some(open), _) if character == open => quote = None,
            (Some(_), _) => current.push(character),
            (None, '\'' | '"') => quote = Some(character),
            (None, '.') => segments.push(std::mem::take(&mut current).trim().to_string()),
            (None, _) => current.push(character),
        }
    }
    segments.push(current.trim().to_string());
    segments
}

fn is_dependency_path(segments: &[String]) -> bool {
    let is_kind = |segment: Option<&String>| {
        segment.is_some_and(|name| DEPENDENCY_TABLES.contains(&name.as_str()))
    };
    is_kind(segments.first())
        || (segments.first().map(String::as_str) == Some("target") && is_kind(segments.get(2)))
}

fn dependency_tables_in(manifest: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut table: Vec<String> = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[') {
            let header = header.trim_start_matches('[');
            let header = header.split(']').next().unwrap_or_default();
            table = key_segments(header);
            if is_dependency_path(&table) {
                found.push(header.trim().to_string());
            }
        } else if let Some((key, _)) = line.split_once('=') {
            let mut path = table.clone();
            path.extend(key_segments(key));
            if !is_dependency_path(&table) && is_dependency_path(&path) {
                found.push(key.trim().to_string());
            }
        }
    }
    found
}

#[test]
fn the_core_depends_on_the_standard_library_only() {
    let manifest = fs::read_to_string(repository().join(CORE_MANIFEST)).unwrap();
    let tables = dependency_tables_in(&manifest);
    assert!(
        tables.is_empty(),
        "{CORE_MANIFEST} declares dependencies (D-0036): {}",
        tables.join(", ")
    );
}

#[test]
fn a_dependency_table_is_found_in_a_manifest() {
    let manifest = "[package]\nname = \"x\"\n[dependencies]\nserde_json = \"1\"\n[target.'cfg(unix)'.dev-dependencies]\n";
    assert_eq!(
        dependency_tables_in(manifest),
        ["dependencies", "target.'cfg(unix)'.dev-dependencies"]
    );
    assert!(dependency_tables_in("[package]\n[lints]\n").is_empty());
}

#[test]
fn every_form_of_a_dependency_table_is_found() {
    let forms = [
        "[dependencies]\n",
        "[dev-dependencies]\n",
        "[build-dependencies]\n",
        "[dependencies.serde_json]\nversion = \"1\"\n",
        "[dev-dependencies.serde_json]\n",
        "[build-dependencies.cc]\n",
        "[target.'cfg(unix)'.dependencies]\n",
        "[target.'cfg(unix)'.dependencies.foo]\n",
        "[target.x86_64-unknown-linux-gnu.build-dependencies.foo]\n",
        "[target.\"cfg(any(unix, windows))\".dev-dependencies]\n",
        "[ dependencies . serde_json ]\n",
        "dependencies.serde_json = \"1\"\n",
        "dependencies = { serde_json = \"1\" }\n",
        "[target.'cfg(unix)']\ndependencies.foo = \"1\"\n",
        "[target.'cfg(unix)']\ndev-dependencies = {}\n",
    ];
    for form in forms {
        assert_eq!(dependency_tables_in(form).len(), 1, "{form}");
    }
}

#[test]
fn a_manifest_without_a_dependency_table_is_clean() {
    let manifest = "[package]\nname = \"dependencies\"\ndescription = \"[dependencies]\"\n[lints.rust]\nunsafe_code = \"forbid\"\n[target.'cfg(unix)'.lints]\n[features]\ndependencies = []\n";
    assert!(dependency_tables_in(manifest).is_empty());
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
fn an_allowed_import_is_left_alone() {
    assert_eq!(
        names_it_must_not("use std::collections::{BTreeMap, BTreeSet};\n", &DOMAIN),
        Vec::<String>::new()
    );
}
