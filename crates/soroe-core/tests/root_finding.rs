#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use soroe_core::application::{
    FoundRoot, NoRoot, RepositoryLayout, RootRequest, Surroundings, find_root,
};
use soroe_core::domain::{PathRefusal, Standpoint};
use soroe_core::infrastructure::Checkouts;

struct Scratch {
    base: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("soroe-root-finding-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        Self {
            base: base.canonicalize().unwrap(),
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.base.join(relative)
    }

    fn make(&self, relative: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn layout(&self) -> Checkouts {
        Checkouts::bounded_by([self.base.clone()])
    }

    fn surroundings(&self, relative: &str) -> Surroundings {
        self.layout().surroundings(&self.path(relative))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn segments(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

#[test]
fn the_nearest_working_tree_above_holds_the_directory() {
    let scratch = Scratch::new("nearest");
    scratch.make("repo/.git");
    scratch.make("repo/docs/decisions");
    scratch.make("repo/crates/core/src");
    assert_eq!(
        scratch.surroundings("repo/crates/core/src"),
        Surroundings::Checkout {
            top: scratch.path("repo"),
            standpoint: Standpoint::below_the_root(segments(&["crates", "core", "src"])),
            nested_knowledge: None,
        }
    );
    assert_eq!(
        scratch.surroundings("repo"),
        Surroundings::Checkout {
            top: scratch.path("repo"),
            standpoint: Standpoint::at_the_root(),
            nested_knowledge: None,
        }
    );
}

#[test]
fn a_worktree_or_a_submodule_marked_by_a_git_file_is_a_working_tree() {
    let scratch = Scratch::new("git-file");
    scratch.make("tree/src");
    fs::write(scratch.path("tree/.git"), "gitdir: /elsewhere\n").unwrap();
    assert_eq!(
        scratch.surroundings("tree/src"),
        Surroundings::Checkout {
            top: scratch.path("tree"),
            standpoint: Standpoint::below_the_root(segments(&["src"])),
            nested_knowledge: None,
        }
    );
}

#[test]
fn a_nested_working_tree_stops_the_walk_even_without_knowledge() {
    let scratch = Scratch::new("nested");
    scratch.make("repo/.git");
    scratch.make("repo/docs/decisions");
    scratch.make("repo/vendor/other/.git");
    scratch.make("repo/vendor/other/src");
    assert_eq!(
        scratch.surroundings("repo/vendor/other/src"),
        Surroundings::Checkout {
            top: scratch.path("repo/vendor/other"),
            standpoint: Standpoint::below_the_root(segments(&["src"])),
            nested_knowledge: None,
        }
    );
}

#[test]
fn a_git_directory_or_a_bare_repository_has_no_working_tree() {
    let scratch = Scratch::new("bare");
    for relative in [
        "bare.git/objects",
        "bare.git/refs/heads",
        "repo/.git/objects",
        "repo/.git/refs",
    ] {
        scratch.make(relative);
    }
    fs::write(scratch.path("bare.git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(scratch.path("repo/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
    assert_eq!(
        scratch.surroundings("bare.git/refs/heads"),
        Surroundings::GitDirectory(scratch.path("bare.git"))
    );
    assert_eq!(
        scratch.surroundings("repo/.git/refs"),
        Surroundings::GitDirectory(scratch.path("repo/.git"))
    );
}

#[test]
fn the_walk_stops_below_a_ceiling_and_names_the_knowledge_it_met() {
    let scratch = Scratch::new("ceiling");
    scratch.make("plain/docs/scopes");
    scratch.make("plain/src");
    assert_eq!(
        scratch.surroundings("plain/src"),
        Surroundings::NoCheckout {
            knowledge: Some(scratch.path("plain")),
        }
    );
    scratch.make("above/.git");
    scratch.make("above/below/deep");
    let bounded = Checkouts::bounded_by([scratch.path("above/below")]);
    assert_eq!(
        bounded.surroundings(&scratch.path("above/below/deep")),
        Surroundings::NoCheckout { knowledge: None }
    );
    assert_eq!(
        bounded.surroundings(&scratch.path("above/below")),
        Surroundings::Checkout {
            top: scratch.path("above"),
            standpoint: Standpoint::below_the_root(segments(&["below"])),
            nested_knowledge: None,
        }
    );
}

#[test]
fn a_ceiling_that_is_not_absolute_is_ignored() {
    let scratch = Scratch::new("relative-ceiling");
    scratch.make("repo/.git");
    scratch.make("repo/src");
    let layout = Checkouts::bounded_by([scratch.base.clone(), PathBuf::from("repo")]);
    assert!(matches!(
        layout.surroundings(&scratch.path("repo/src")),
        Surroundings::Checkout { .. }
    ));
}

#[test]
fn a_named_directory_is_walked_from_where_it_really_is() {
    let scratch = Scratch::new("named");
    scratch.make("repo/.git");
    scratch.make("repo/src/core");
    let through_parents = scratch.path("repo/src/core/../..");
    assert_eq!(
        scratch.layout().surroundings(&through_parents),
        Surroundings::Checkout {
            top: scratch.path("repo"),
            standpoint: Standpoint::at_the_root(),
            nested_knowledge: None,
        }
    );
    assert_eq!(
        find_root(
            &scratch.layout(),
            RootRequest::Named(scratch.path("repo/src"))
        ),
        Err(NoRoot::BelowTheRoot {
            named: scratch.path("repo/src"),
            top: scratch.path("repo"),
        })
    );
    scratch.make("repo/src/docs/decisions");
    assert_eq!(
        find_root(
            &scratch.layout(),
            RootRequest::Named(scratch.path("repo/src"))
        ),
        Ok(FoundRoot {
            directory: scratch.path("repo/src"),
            standpoint: Standpoint::at_the_root(),
        })
    );
}

#[test]
fn a_path_below_the_root_is_split_into_segments() {
    let scratch = Scratch::new("below");
    let root = scratch.make("repo");
    let layout = scratch.layout();
    assert_eq!(
        layout.segments_below(&root, &root.join("docs/README.md")),
        Ok(segments(&["docs", "README.md"]))
    );
    assert_eq!(
        layout.segments_below(&root, &root.join("a/../../x")),
        Ok(segments(&["a", "..", "..", "x"]))
    );
    assert_eq!(
        layout.segments_below(&root, &scratch.path("other/x")),
        Err(PathRefusal::OutsideTheRepository)
    );
}

#[cfg(unix)]
#[test]
fn a_path_through_a_link_to_the_root_is_below_the_root() {
    let scratch = Scratch::new("link");
    let root = scratch.make("repo");
    scratch.make("repo/docs");
    std::os::unix::fs::symlink(&root, scratch.path("alias")).unwrap();
    assert_eq!(
        scratch
            .layout()
            .segments_below(&root, &scratch.path("alias/docs/README.md")),
        Ok(segments(&["docs", "README.md"]))
    );
}

#[test]
fn knowledge_without_a_git_entry_below_the_top_of_a_checkout_is_remembered() {
    let scratch = Scratch::new("vendored");
    scratch.make("outer/.git");
    scratch.make("outer/docs/decisions");
    scratch.make("outer/vendor/proj/docs/scopes");
    scratch.make("outer/vendor/proj/src");
    assert_eq!(
        scratch.surroundings("outer/vendor/proj/src"),
        Surroundings::Checkout {
            top: scratch.path("outer"),
            standpoint: Standpoint::below_the_root(segments(&["vendor", "proj", "src"])),
            nested_knowledge: Some(scratch.path("outer/vendor/proj")),
        }
    );
    assert_eq!(
        scratch.surroundings("outer"),
        Surroundings::Checkout {
            top: scratch.path("outer"),
            standpoint: Standpoint::at_the_root(),
            nested_knowledge: None,
        }
    );
    let refused = find_root(
        &scratch.layout(),
        RootRequest::FromHere(scratch.path("outer/vendor/proj/src")),
    )
    .unwrap_err();
    assert_eq!(
        refused,
        NoRoot::InsideAnotherRepository {
            start: scratch.path("outer/vendor/proj/src"),
            inner: scratch.path("outer/vendor/proj"),
            top: scratch.path("outer"),
        }
    );
    for named in ["outer", "outer/vendor/proj"] {
        assert!(
            find_root(&scratch.layout(), RootRequest::Named(scratch.path(named))).is_ok(),
            "{named}"
        );
    }
}

#[test]
fn a_named_root_that_is_missing_or_a_file_is_refused_with_its_own_message() {
    let scratch = Scratch::new("named-kinds");
    scratch.make("repo/.git");
    fs::write(scratch.path("repo/Cargo.toml"), "").unwrap();
    assert_eq!(
        find_root(
            &scratch.layout(),
            RootRequest::Named(scratch.path("repo/Cargo.toml"))
        ),
        Err(NoRoot::RootNotADirectory(scratch.path("repo/Cargo.toml")))
    );
    assert_eq!(
        find_root(
            &scratch.layout(),
            RootRequest::Named(scratch.path("repo/missing"))
        ),
        Err(NoRoot::MissingRoot(scratch.path("repo/missing")))
    );
}

#[cfg(unix)]
#[test]
fn a_directory_whose_name_is_not_utf8_has_a_standpoint_that_reads_no_relative_path() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let scratch = Scratch::new("not-utf8");
    scratch.make("repo/.git");
    let odd = scratch.path("repo").join(OsStr::from_bytes(b"\xff"));
    fs::create_dir_all(&odd).unwrap();
    assert_eq!(
        scratch.layout().surroundings(&odd),
        Surroundings::Checkout {
            top: scratch.path("repo"),
            standpoint: Standpoint::NotUtf8,
            nested_knowledge: None,
        }
    );
}

#[cfg(unix)]
#[test]
fn an_absolute_path_with_a_name_that_is_not_utf8_is_refused_as_such() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let scratch = Scratch::new("not-utf8-absolute");
    let root = scratch.make("repo");
    let odd = root.join(OsStr::from_bytes(b"\xff")).join("x.rs");
    assert_eq!(
        scratch.layout().segments_below(&root, &odd),
        Err(PathRefusal::NotUtf8)
    );
}
