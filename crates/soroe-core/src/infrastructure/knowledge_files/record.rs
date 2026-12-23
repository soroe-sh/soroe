use super::FIRST_LINE;
use super::fields::Fields;
use crate::domain::{
    AlreadyKnown, AtLeastOne, DECISIONS_FOLDER, Decision, DecisionId, DecisionText, GATES_FOLDER,
    Gate, GateId, Knowledge, Origin, Owner, PathPattern, Proof, Reference, SCOPES_FOLDER, Scope,
    ScopeId, Status, TICKETS_FOLDER, TextLine, Ticket, TicketId, TicketStatus, TicketText,
};

pub(super) const DECISION: &str = "## Decision";
const WHY: &str = "## Why";
pub(super) const PROOF: &str = "## Proof";
const CHECK: &str = "## Check";
const DECISION_SECTIONS: [&str; 3] = [DECISION, WHY, CHECK];
const GOAL: &str = "## Goal";
const DONE_WHEN: &str = "## Done when";
const TICKET_SECTIONS: [&str; 2] = [GOAL, DONE_WHEN];
const BULLET_MARKERS: [&str; 3] = ["- ", "* ", "+ "];
const WHY_ABANDONED: &str = "## Why abandoned";
const ABANDONED_TICKET_SECTIONS: [&str; 1] = [WHY_ABANDONED];
const LENGTH_OF_A_NUMBERED_ID: usize = 6;

pub(super) trait Record: Sized {
    const DIRECTORY: &'static str;

    fn reference_announced_by(stem: &str) -> Option<Reference>;

    fn read(fields: &mut Fields<'_>, stem: &str) -> Option<Self>;

    fn reference(&self) -> Reference;

    fn join(self, knowledge: &mut Knowledge) -> Result<(), AlreadyKnown>;
}

impl Record for Scope {
    const DIRECTORY: &'static str = SCOPES_FOLDER;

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
        let owners = fields.at_least_one("owners").and_then(|owners| {
            let parsed: Vec<Option<Owner>> = owners
                .as_slice()
                .iter()
                .map(|owner| fields.owner("owners", owner))
                .collect();
            AtLeastOne::from_vec(parsed.into_iter().collect::<Option<Vec<Owner>>>()?)
        });
        let paths = fields.at_least_one("paths").and_then(|patterns| {
            let parsed: Vec<Option<PathPattern>> = patterns
                .as_slice()
                .iter()
                .map(|pattern| fields.path_pattern("paths", pattern))
                .collect();
            AtLeastOne::from_vec(parsed.into_iter().collect::<Option<Vec<PathPattern>>>()?)
        });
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
    const DIRECTORY: &'static str = DECISIONS_FOLDER;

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
        let amended = match fields.optional_scalar("amended") {
            Some(text) => fields.day("amended", &text).map(Some),
            None => Some(None),
        };
        let replaces = fields
            .optional_list("replaces")
            .unwrap_or_default()
            .iter()
            .map(|target| fields.decision_id("replaces", target))
            .collect::<Option<Vec<DecisionId>>>();
        fields.require_sections(&DECISION_SECTIONS);
        let text = DecisionText {
            decision: fields.text_under(DECISION),
            why: fields.text_under(WHY),
            check: fields.text_under(CHECK),
        };
        id?;
        Some(Self {
            id: announced?,
            title: title?,
            status: status?,
            scope: scope?,
            origin: origin?,
            date: date?,
            amended: amended?,
            replaces: replaces?,
            text,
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
    const DIRECTORY: &'static str = GATES_FOLDER;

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
            written_proof: fields.text_under(PROOF),
        })
    }

    fn reference(&self) -> Reference {
        self.id.clone().into()
    }

    fn join(self, knowledge: &mut Knowledge) -> Result<(), AlreadyKnown> {
        knowledge.add_gate(self)
    }
}

impl Record for Ticket {
    const DIRECTORY: &'static str = TICKETS_FOLDER;

    fn reference_announced_by(stem: &str) -> Option<Reference> {
        ticket_id_announced_by(stem).map(Reference::from)
    }

    fn read(fields: &mut Fields<'_>, stem: &str) -> Option<Self> {
        let announced = ticket_id_announced_by(stem);
        let id = match &announced {
            Some(announced) => fields.id_matching(announced.as_str()),
            None => {
                fields.report(
                    FIRST_LINE,
                    "name a ticket file `T-0000-short-title.md`: `T-`, four digits, then a lowercase title",
                );
                fields.scalar("id")
            }
        };
        let title = fields.scalar("title");
        let status = fields.one_of("status", TicketStatus::parse, &TicketStatus::choices());
        let scope = fields.scalar("scope").and_then(|text| {
            fields.scope_id("scope", &text, |text| format!("`{text}` is not a scope"))
        });
        let date = fields
            .scalar("date")
            .and_then(|text| fields.day("date", &text));
        let decisions = fields
            .optional_list("decisions")
            .unwrap_or_default()
            .iter()
            .map(|decision| fields.decision_id("decisions", decision))
            .collect::<Option<Vec<DecisionId>>>();
        let after = fields
            .optional_list("after")
            .unwrap_or_default()
            .iter()
            .map(|earlier| fields.ticket_id("after", earlier))
            .collect::<Option<Vec<TicketId>>>();
        fields.require_written_sections(&TICKET_SECTIONS);
        if status == Some(TicketStatus::Abandoned) {
            fields.require_written_sections(&ABANDONED_TICKET_SECTIONS);
        }
        let text = TicketText {
            goal: fields.text_under(GOAL),
            done_when: conditions_in(&fields.lines_under(DONE_WHEN)),
        };
        let abandoned_for = fields
            .lines_under(WHY_ABANDONED)
            .into_iter()
            .map(without_a_bullet)
            .filter(|line| !line.is_empty())
            .filter_map(TextLine::parse)
            .collect();
        id?;
        Some(Self {
            id: announced?,
            title: title?,
            status: status?,
            scope: scope?,
            date: date?,
            decisions: decisions?,
            after: after?,
            abandoned_for,
            text,
        })
    }

    fn reference(&self) -> Reference {
        self.id.clone().into()
    }

    fn join(self, knowledge: &mut Knowledge) -> Result<(), AlreadyKnown> {
        knowledge.add_ticket(self)
    }
}

fn after_a_bullet(line: &str) -> Option<&str> {
    BULLET_MARKERS
        .iter()
        .find_map(|marker| line.strip_prefix(marker))
}

fn without_a_bullet(line: &str) -> &str {
    let trimmed = line.trim();
    if BULLET_MARKERS
        .iter()
        .any(|marker| trimmed == marker.trim_end())
    {
        return "";
    }
    after_a_bullet(line).map_or(line, str::trim)
}

fn conditions_in(lines: &[&str]) -> Vec<String> {
    let mut conditions: Vec<String> = Vec::new();
    for line in lines {
        let bullet = after_a_bullet(line);
        match (bullet, conditions.last_mut()) {
            (Some(condition), _) => conditions.push(condition.trim().to_string()),
            (None, Some(previous)) => {
                previous.push(' ');
                previous.push_str(line);
            }
            (None, None) => conditions.push((*line).to_string()),
        }
    }
    conditions
}

fn decision_id_announced_by(stem: &str) -> Option<DecisionId> {
    numbered_id_announced_by(stem).and_then(DecisionId::parse)
}

fn ticket_id_announced_by(stem: &str) -> Option<TicketId> {
    numbered_id_announced_by(stem).and_then(TicketId::parse)
}

fn numbered_id_announced_by(stem: &str) -> Option<&str> {
    let (id, title) = stem.split_at_checked(LENGTH_OF_A_NUMBERED_ID)?;
    let title = title.strip_prefix('-')?;
    is_a_short_title(title).then_some(id)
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

    #[test]
    fn each_bullet_is_a_condition_and_a_line_without_one_continues_it() {
        assert_eq!(
            conditions_in(&[
                "- One command serves a page",
                "on the local machine.",
                "* It writes nothing.",
                "+ It reads through the core.",
            ]),
            [
                "One command serves a page on the local machine.",
                "It writes nothing.",
                "It reads through the core.",
            ]
        );
        assert_eq!(conditions_in(&["A sentence alone."]), ["A sentence alone."]);
        assert!(conditions_in(&[]).is_empty());
    }

    #[test]
    fn a_reason_written_as_a_bullet_reads_without_its_bullet() {
        assert_eq!(
            without_a_bullet("- Superseded by T-0005."),
            "Superseded by T-0005."
        );
        assert_eq!(without_a_bullet("*  Too costly."), "Too costly.");
        assert_eq!(without_a_bullet("Superseded."), "Superseded.");
        assert_eq!(
            without_a_bullet("-1 is not a bullet."),
            "-1 is not a bullet."
        );
    }

    #[test]
    fn a_ticket_file_name_announces_its_id() {
        assert_eq!(
            ticket_id_announced_by("T-0003-choose-a-licence"),
            TicketId::parse("T-0003")
        );
        assert_eq!(ticket_id_announced_by("D-0003-choose-a-licence"), None);
    }
}
