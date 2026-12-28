#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standpoint {
    Below(Vec<String>),
    NotUtf8,
}

impl Standpoint {
    pub fn at_the_root() -> Self {
        Self::Below(Vec::new())
    }

    pub fn below_the_root(segments: Vec<String>) -> Self {
        Self::Below(segments)
    }

    pub fn is_the_root(&self) -> bool {
        matches!(self, Self::Below(segments) if segments.is_empty())
    }
}
