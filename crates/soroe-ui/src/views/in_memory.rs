use soroe_core::application::{
    Finding, KnowledgeSource, Reading, Report, SourceUnavailable, check,
};
use soroe_core::domain::{
    AtLeastOne, Day, Decision, DecisionId, DecisionText, Gate, GateId, Origin, PathPattern, Proof,
    Scope, ScopeId, Status, TextLine, Ticket, TicketId, TicketStatus, TicketText,
};

pub const HOSTILE: &str = "<script>alert(\"x\")</script> & 'quotes'";
pub const HOSTILE_ESCAPED: &str =
    "&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; &#39;quotes&#39;";

pub struct InMemory(pub Reading);

impl KnowledgeSource for InMemory {
    fn read(&self) -> Result<Reading, SourceUnavailable> {
        Ok(self.0.clone())
    }
}

pub struct Unplugged;

impl KnowledgeSource for Unplugged {
    fn read(&self) -> Result<Reading, SourceUnavailable> {
        Err(SourceUnavailable("the disk is gone".to_string()))
    }
}

fn decision_id(text: &str) -> DecisionId {
    DecisionId::parse(text).unwrap()
}

fn scope_id(text: &str) -> ScopeId {
    ScopeId::parse(text).unwrap()
}

fn day(text: &str) -> Day {
    Day::parse(text).unwrap()
}

fn scope(id: &str, owners: &[&str], paths: &[&str], inherits: Option<&str>) -> Scope {
    Scope {
        id: scope_id(id),
        title: id.to_string(),
        owners: AtLeastOne::from_vec(
            owners
                .iter()
                .map(|owner| soroe_core::domain::Owner::parse(owner).unwrap())
                .collect(),
        )
        .unwrap(),
        paths: AtLeastOne::from_vec(
            paths
                .iter()
                .map(|path| PathPattern::parse(path).unwrap())
                .collect(),
        )
        .unwrap(),
        inherits: inherits.map(scope_id),
    }
}

fn decision(id: &str, title: &str, status: Status, scope: &str, replaces: &[&str]) -> Decision {
    Decision {
        id: decision_id(id),
        title: title.to_string(),
        status,
        scope: scope_id(scope),
        origin: Origin::Stated,
        date: day("2026-12-20"),
        amended: None,
        replaces: replaces.iter().map(|id| decision_id(id)).collect(),
        text: DecisionText {
            decision: format!("The text of {id}."),
            why: "Because.".to_string(),
            check: "None yet.".to_string(),
        },
    }
}

fn gate(id: &str, enforces: &[&str], proven: Proof) -> Gate {
    Gate {
        id: GateId::parse(id).unwrap(),
        title: format!("The gate {id}"),
        enforces: AtLeastOne::from_vec(enforces.iter().map(|id| decision_id(id)).collect())
            .unwrap(),
        command: format!("cargo test --test {id}"),
        proven,
        written_proof: String::new(),
    }
}

fn ticket(id: &str, title: &str, status: TicketStatus) -> Ticket {
    Ticket {
        id: TicketId::parse(id).unwrap(),
        title: title.to_string(),
        status,
        scope: scope_id("billing"),
        date: day("2026-12-21"),
        decisions: Vec::new(),
        after: Vec::new(),
        abandoned_for: Vec::new(),
        text: TicketText {
            goal: format!("The goal of {id}."),
            done_when: vec![format!("{id} is done.")],
        },
    }
}

pub fn sound_reading() -> Reading {
    let mut reading = Reading::default();
    let knowledge = &mut reading.knowledge;
    knowledge
        .add_scope(scope("cross-cutting", &["ana"], &["**"], None))
        .unwrap();
    knowledge
        .add_scope(scope(
            "billing",
            &["karim", "lea"],
            &["billing/**"],
            Some("cross-cutting"),
        ))
        .unwrap();
    knowledge
        .add_decision(decision(
            "D-0001",
            "Amounts in cents",
            Status::Accepted,
            "billing",
            &[],
        ))
        .unwrap();
    knowledge
        .add_decision(decision(
            "D-0002",
            "Offsets for pages",
            Status::Replaced,
            "cross-cutting",
            &[],
        ))
        .unwrap();
    let mut hostile = decision(
        "D-0003",
        HOSTILE,
        Status::Accepted,
        "cross-cutting",
        &["D-0002"],
    );
    hostile.text.decision = HOSTILE.to_string();
    knowledge.add_decision(hostile).unwrap();
    knowledge
        .add_decision(decision(
            "D-0004",
            "No cache",
            Status::Proposed,
            "cross-cutting",
            &[],
        ))
        .unwrap();
    knowledge
        .add_decision(decision(
            "D-0005",
            "Amounts in mills",
            Status::Proposed,
            "billing",
            &["D-0001"],
        ))
        .unwrap();
    knowledge
        .add_gate(gate(
            "no-float-money",
            &["D-0001", "D-0005"],
            Proof::On(day("2026-11-12")),
        ))
        .unwrap();
    knowledge
        .add_gate(gate("cursor-only", &["D-0003"], Proof::Never))
        .unwrap();
    let mut refund = ticket("T-0001", "Refunds", TicketStatus::InProgress);
    refund.decisions = vec![decision_id("D-0001")];
    knowledge.add_ticket(refund).unwrap();
    let mut export = ticket("T-0002", HOSTILE, TicketStatus::Todo);
    export.after = vec![TicketId::parse("T-0001").unwrap()];
    export.text.goal = HOSTILE.to_string();
    knowledge.add_ticket(export).unwrap();
    let mut dropped = ticket("T-0003", "Old export", TicketStatus::Abandoned);
    dropped.abandoned_for = vec![TextLine::parse("Superseded by T-0002.").unwrap()];
    knowledge.add_ticket(dropped).unwrap();
    reading
}

pub fn problem() -> Finding {
    Finding {
        path: "docs/decisions/notes.txt".into(),
        line: 1,
        message: format!("only Markdown {HOSTILE}"),
    }
}

pub fn reading_with_problems() -> Reading {
    let mut reading = sound_reading();
    reading.findings.push(problem());
    reading
}

pub fn report_of(reading: Reading) -> Report {
    check(&InMemory(reading)).unwrap()
}

pub fn sound() -> Report {
    report_of(sound_reading())
}

pub fn empty() -> Report {
    report_of(Reading::default())
}

pub fn with_problems() -> Report {
    report_of(reading_with_problems())
}
