use super::{AtLeastOne, ScopeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub id: ScopeId,
    pub title: String,
    pub owners: AtLeastOne<String>,
    pub paths: AtLeastOne<String>,
    pub inherits: Option<ScopeId>,
}
