use super::{AtLeastOne, PathPattern, RepositoryPath, ScopeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub id: ScopeId,
    pub title: String,
    pub owners: AtLeastOne<String>,
    pub paths: AtLeastOne<PathPattern>,
    pub inherits: Option<ScopeId>,
}

impl Scope {
    pub fn covers(&self, path: &RepositoryPath) -> bool {
        self.paths
            .as_slice()
            .iter()
            .any(|pattern| pattern.matches(path))
    }
}
