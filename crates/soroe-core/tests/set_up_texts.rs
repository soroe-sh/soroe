#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;

use soroe_core::domain::{PULL_REQUEST_TEMPLATE_FILE, PULL_REQUEST_TEMPLATE_TEXT};

#[test]
fn the_template_is_the_one_of_this_repository_byte_for_byte() {
    let ours = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PULL_REQUEST_TEMPLATE_FILE),
    )
    .unwrap();
    assert_eq!(PULL_REQUEST_TEMPLATE_TEXT, ours);
}
