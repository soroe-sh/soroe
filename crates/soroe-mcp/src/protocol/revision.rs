#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Era {
    Stateless,
    Handshake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revision {
    V2026_07_28,
    V2025_11_25,
    V2025_06_18,
}

impl Revision {
    pub const SUPPORTED_NEWEST_FIRST: [Self; 3] =
        [Self::V2026_07_28, Self::V2025_11_25, Self::V2025_06_18];

    pub const NEWEST_WITH_A_HANDSHAKE: Self = Self::V2025_11_25;

    pub fn parse(text: &str) -> Option<Self> {
        Self::SUPPORTED_NEWEST_FIRST
            .into_iter()
            .find(|revision| revision.as_str() == text)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::V2026_07_28 => "2026-07-28",
            Self::V2025_11_25 => "2025-11-25",
            Self::V2025_06_18 => "2025-06-18",
        }
    }

    pub fn era(self) -> Era {
        match self {
            Self::V2026_07_28 => Era::Stateless,
            Self::V2025_11_25 | Self::V2025_06_18 => Era::Handshake,
        }
    }

    pub fn agreed_for_a_handshake(asked: &str) -> Self {
        Self::parse(asked)
            .filter(|revision| revision.era() == Era::Handshake)
            .unwrap_or(Self::NEWEST_WITH_A_HANDSHAKE)
    }

    pub fn supported() -> Vec<&'static str> {
        Self::SUPPORTED_NEWEST_FIRST.map(Self::as_str).to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revision_reads_back_as_it_is_written() {
        for revision in Revision::SUPPORTED_NEWEST_FIRST {
            assert_eq!(Revision::parse(revision.as_str()), Some(revision));
        }
        assert_eq!(Revision::parse("2024-11-05"), None);
    }

    #[test]
    fn only_the_newest_revision_is_stateless() {
        assert_eq!(Revision::V2026_07_28.era(), Era::Stateless);
        assert_eq!(Revision::V2025_11_25.era(), Era::Handshake);
        assert_eq!(Revision::V2025_06_18.era(), Era::Handshake);
    }

    #[test]
    fn a_handshake_keeps_a_supported_version_and_otherwise_offers_the_newest() {
        assert_eq!(
            Revision::agreed_for_a_handshake("2025-06-18"),
            Revision::V2025_06_18
        );
        for asked in ["2024-11-05", "2025-03-26", "2026-07-28", "anything"] {
            assert_eq!(
                Revision::agreed_for_a_handshake(asked),
                Revision::V2025_11_25,
                "{asked}"
            );
        }
    }
}
