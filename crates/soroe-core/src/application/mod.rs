mod check;
mod root_finding;

pub use check::{
    Finding, KnowledgeSource, Location, Locations, Reading, Report, SourceUnavailable, check,
};
pub use root_finding::{
    FoundRoot, NoRoot, PathKind, RepositoryLayout, RootRequest, Surroundings, find_root,
};
