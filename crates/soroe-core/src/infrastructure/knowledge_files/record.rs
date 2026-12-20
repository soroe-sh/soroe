use super::FIRST_LINE;
use super::fields::Fields;
use crate::domain::{
    AlreadyKnown, AtLeastOne, Decision, DecisionId, Gate, GateId, Knowledge, Origin, Proof,
    Reference, Scope, ScopeId, Status,
};

const DECISION_SECTIONS: [&str; 3] = ["## Decision", "## Why", "## Check"];

pub(super) trait Record: Sized {
    const DIRECTORY: &'static str;

    fn reference_announced_by(stem: &str) -> Option<Reference>;

    fn read(fields: &mut Fields<'_>, stem: &str) -> Option<Self>;

    fn reference(&self) -> Reference;

    fn join(self, knowledge: &mut Knowledge) -> Result<(), AlreadyKnown>;
}

impl Record for Scope {
    const DIRECTORY: &'static str = "docs/scopes";

    fn reference_announced_by(stem: &str) -> Option<Reference> {
        ScopeId::parse(stem).map(Reference::from)
    }

    fn read(fields: &mut Fields<'_>, stem: &str) -> Option<Self> {
        let announced = ScopeId::parse(stem);
        if announced.is_none() {
            fields.report(
                FIRST_LINE,
                "name a scope file `<id>.md`, with lowercase letters, digits and hyphens",
            );
        }
        let id = fields.id_matching(stem);
        let title = fields.scalar("title");
        let owners = fields.at_least_one("owners");
        let paths = fields.at_least_one("paths");
        let inherits = match fields.optional_scalar("inherits") {
            Some(parent) => Some(fields.scope_id("inherits", &parent, |parent| {
                format!("it inherits from `{parent}`, which is not a scope")
            })?),
            None => None,
        };
        id?;
        Some(Self {
            id: announced?,
            title: title?,
            owners: owners?,
            paths: paths?,
            inherits,
        })
    }

    fn reference(&self) -> Reference {
        self.id.clone().into()
    }

    fn join(self, knowledge: &mut Knowledge) -> Result<(), AlreadyKnown> {
        knowledge.add_scope(self)
    }
}

impl Record for Decision {
    const DIRECTORY: &'static str = "docs/decisions";

    fn reference_announced_by(stem: &str) -> Option<Reference> {
        decision_id_announced_by(stem).map(Reference::from)
    }

    fn read(fields: &mut Fields<'_>, stem: &str) -> Option<Self> {
        let announced = decision_id_announced_by(stem);
        let id = match &announced {
            Some(announced) => fields.id_matching(announced.as_str()),
            None => {
                fields.report(
                    FIRST_LINE,
                    "name a decision file `D-0000-short-title.md`: `D-`, four digits, then a lowercase title",
                );
                fields.scalar("id")
            }
        };
        let title = fields.scalar("title");
        let status = fields.one_of("status", Status::parse, Status::CHOICES);
        let scope = fields.scalar("scope").and_then(|text| {
            fields.scope_id("scope", &text, |text| format!("`{text}` is not a scope"))
        });
        let origin = fields.one_of("origin", Origin::parse, Origin::CHOICES);
        let date = fields
            .scalar("date")
            .and_then(|text| fields.day("date", &text));
        let replaces = fields
            .optional_list("replaces")
            .unwrap_or_default()
            .iter()
            .map(|target| fields.decision_id("replaces", target))
            .collect::<Option<Vec<DecisionId>>>();
        fields.require_sections(&DECISION_SECTIONS);
        id?;
        Some(Self {
            id: announced?,
            title: title?,
            status: status?,
            scope: scope?,
            origin: origin?,
            date: date?,
            replaces: replaces?,
        })
    }

    fn reference(&self) -> Reference {
        self.id.clone().into()
    }

    fn join(self, knowledge: &mut Knowledge) -> Result<(), AlreadyKnown> {
        knowledge.add_decision(self)
    }
}

impl Record for Gate {
    const DIRECTORY: &'static str = "docs/gates";

    fn reference_announced_by(stem: &str) -> Option<Reference> {
        GateId::parse(stem).map(Reference::from)
    }

    fn read(fields: &mut Fields<'_>, stem: &str) -> Option<Self> {
        let announced = GateId::parse(stem);
        if announced.is_none() {
            fields.report(
                FIRST_LINE,
                "name a gate file `<id>.md`, with lowercase letters, digits and hyphens",
            );
        }
        let id = fields.id_matching(stem);
        let title = fields.scalar("title");
        let enforces = fields.at_least_one("enforces").and_then(|targets| {
            let targets = targets
                .as_slice()
                .iter()
                .map(|target| fields.decision_id("enforces", target))
                .collect::<Option<Vec<DecisionId>>>()?;
            AtLeastOne::from_vec(targets)
        });
        let command = fields.scalar("command");
        let proven = fields.scalar("proven").and_then(|text| {
            let proof = Proof::parse(&text);
            if proof.is_none() {
                fields.report_not_a_day("proven", &text);
            }
            proof
        });
        id?;
        Some(Self {
            id: announced?,
            title: title?,
            enforces: enforces?,
            command: command?,
            proven: proven?,
        })
    }

    fn reference(&self) -> Reference {
        self.id.clone().into()
    }

    fn join(self, knowledge: &mut Knowledge) -> Result<(), AlreadyKnown> {
        knowledge.add_gate(self)
    }
}

fn decision_id_announced_by(stem: &str) -> Option<DecisionId> {
    let (id, title) = stem.split_at_checked(6)?;
    let title = title.strip_prefix('-')?;
    DecisionId::parse(id).filter(|_| is_a_short_title(title))
}

fn is_a_short_title(text: &str) -> bool {
    let is_lowercase_words = text
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    is_lowercase_words && !text.is_empty() && !text.starts_with('-') && !text.ends_with('-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_file_name_announces_its_id() {
        assert_eq!(
            decision_id_announced_by("D-0007-one-write-path"),
            DecisionId::parse("D-0007")
        );
        for stem in [
            "D-0007",
            "D-7-short",
            "d-0007-lower",
            "D-0007-Upper",
            "D-0007-",
            "notes",
        ] {
            assert_eq!(decision_id_announced_by(stem), None, "{stem}");
        }
    }
}
