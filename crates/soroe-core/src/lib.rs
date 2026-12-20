//! Core of soroe.
//!
//! soroe keeps a team's knowledge as files in the repository: decisions,
//! scopes and gates. This crate reads those files and checks that they hold
//! together. Every surface (CLI today, MCP and hooks later) goes through it,
//! so the same rules apply everywhere.

pub mod frontmatter;
pub mod knowledge;

/// Version of the soroe core, taken from the workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
