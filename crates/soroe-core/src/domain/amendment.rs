use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;

use super::{Day, Decision, DecisionId, Description, Knowledge};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision(String);

impl Revision {
    pub fn parse(text: &str) -> Option<Self> {
        let is_one_word = !text.is_empty()
            && !text.starts_with('-')
            && !text
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || c == ':');
        is_one_word.then(|| Self(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedDecision {
    pub id: DecisionId,
    pub date: Day,
    pub amended: Option<Day>,
    pub rule: String,
}

impl RecordedDecision {
    fn last_dated(&self) -> &Day {
        self.amended.as_ref().unwrap_or(&self.date)
    }

    fn states_the_rule_of(&self, other: &Self) -> bool {
        let words = |rule: &str| rule.split_whitespace().collect::<Vec<&str>>().join(" ");
        words(&self.rule) == words(&other.rule)
    }
}

impl From<&Decision> for RecordedDecision {
    fn from(decision: &Decision) -> Self {
        Self {
            id: decision.id.clone(),
            date: decision.date.clone(),
            amended: decision.amended.clone(),
            rule: decision.text.decision.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordedDecisions(BTreeMap<DecisionId, RecordedDecision>);

impl RecordedDecisions {
    pub fn add(&mut self, decision: RecordedDecision) -> Result<(), DecisionId> {
        match self.0.entry(decision.id.clone()) {
            Entry::Occupied(known) => Err(known.key().clone()),
            Entry::Vacant(free) => {
                free.insert(decision);
                Ok(())
            }
        }
    }

    pub fn of(&self, id: &DecisionId) -> Option<&RecordedDecision> {
        self.0.get(id)
    }

    fn iter(&self) -> impl Iterator<Item = &RecordedDecision> {
        self.0.values()
    }
}

impl From<&Knowledge> for RecordedDecisions {
    fn from(knowledge: &Knowledge) -> Self {
        Self(
            knowledge
                .decisions()
                .map(|decision| (decision.id.clone(), RecordedDecision::from(decision)))
                .collect(),
        )
    }
}

pub struct Change<'a> {
    pub main: &'a RecordedDecisions,
    pub base: &'a RecordedDecisions,
    pub head: &'a RecordedDecisions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amendment<'a> {
    pub on_main: &'a RecordedDecision,
    pub before: &'a RecordedDecision,
    pub after: &'a RecordedDecision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmendmentRefusal {
    Undated,
    DatedAsOnMain(Day),
    DatedBeforeTheWordingItChanges { amended: Day, earlier: Day },
    Unnamed,
}

impl<'a> Change<'a> {
    pub fn amendments(&self) -> Vec<Amendment<'a>> {
        self.head
            .iter()
            .filter_map(|after| {
                let on_main = self.main.of(&after.id)?;
                let before = self.base.of(&after.id).unwrap_or(on_main);
                (!after.states_the_rule_of(before)).then_some(Amendment {
                    on_main,
                    before,
                    after,
                })
            })
            .collect()
    }
}

impl Amendment<'_> {
    pub fn id(&self) -> &DecisionId {
        &self.after.id
    }

    pub fn refusals(&self, description: &Description) -> Vec<AmendmentRefusal> {
        let mut refusals = Vec::new();
        match &self.after.amended {
            None => refusals.push(AmendmentRefusal::Undated),
            Some(amended) if self.on_main.amended.as_ref() == Some(amended) => {
                refusals.push(AmendmentRefusal::DatedAsOnMain(amended.clone()));
            }
            Some(amended) if amended < self.before.last_dated() => {
                refusals.push(AmendmentRefusal::DatedBeforeTheWordingItChanges {
                    amended: amended.clone(),
                    earlier: self.before.last_dated().clone(),
                });
            }
            Some(_) => {}
        }
        if !description.names_as_amended(self.id()) {
            refusals.push(AmendmentRefusal::Unnamed);
        }
        refusals
    }
}

impl AmendmentRefusal {
    pub fn message(&self, id: &DecisionId, base: &Revision) -> String {
        let amended = format!(
            "{id} is on the main branch and its `## Decision` section differs from the one at {base}, so this change amends it"
        );
        match self {
            Self::Undated => {
                format!("{amended}: record the day of the amendment in an `amended` key (D-0042)")
            }
            Self::DatedAsOnMain(day) => format!(
                "{amended}, but `amended` still says {day}, as on the main branch: record the day of this amendment (D-0042)"
            ),
            Self::DatedBeforeTheWordingItChanges { amended, earlier } => format!(
                "`amended` is {amended}, earlier than {earlier}, the last day {id} was dated at {base}: an amendment cannot come before the wording it changes (D-0042)"
            ),
            Self::Unnamed => format!(
                "{amended}, but the pull request description does not name {id} under `## Decisions amended` (D-0042)"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::WrittenSection;

    fn id(text: &str) -> DecisionId {
        DecisionId::parse(text).unwrap()
    }

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    fn recorded(id_text: &str, amended: Option<&str>, rule: &str) -> RecordedDecision {
        RecordedDecision {
            id: id(id_text),
            date: day("2026-12-01"),
            amended: amended.map(day),
            rule: rule.to_string(),
        }
    }

    fn decisions(list: &[RecordedDecision]) -> RecordedDecisions {
        let mut decisions = RecordedDecisions::default();
        for decision in list {
            decisions.add(decision.clone()).unwrap();
        }
        decisions
    }

    fn naming(text: &str) -> Description {
        Description::new(vec![WrittenSection::new("Decisions amended", text)])
    }

    fn amended_ids(change: &Change<'_>) -> Vec<String> {
        change
            .amendments()
            .iter()
            .map(|amendment| amendment.id().to_string())
            .collect()
    }

    #[test]
    fn a_revision_is_one_word_that_git_cannot_take_for_an_option() {
        for text in [
            "main",
            "origin/main",
            "HEAD~1",
            "a1b2c3",
            "refs/pull/1/merge",
        ] {
            assert_eq!(
                Revision::parse(text).map(|r| r.to_string()),
                Some(text.to_string())
            );
        }
        for text in ["", "--output=x", "-n", "main branch", "HEAD:docs", "main\n"] {
            assert_eq!(Revision::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn only_a_decision_on_main_whose_rule_changed_is_amended() {
        let main = decisions(&[
            recorded("D-0001", None, "Amounts in cents."),
            recorded("D-0002", None, "Pages by cursor."),
        ]);
        let base = main.clone();
        let head = decisions(&[
            recorded("D-0001", None, "Amounts in mills."),
            recorded("D-0002", None, "Pages   by\ncursor."),
            recorded("D-0003", None, "A new rule."),
        ]);
        let change = Change {
            main: &main,
            base: &base,
            head: &head,
        };
        assert_eq!(amended_ids(&change), ["D-0001"]);
    }

    #[test]
    fn a_decision_not_on_main_is_edited_freely() {
        let main = decisions(&[]);
        let base = decisions(&[recorded("D-0001", None, "First wording.")]);
        let head = decisions(&[recorded("D-0001", None, "Second wording.")]);
        let change = Change {
            main: &main,
            base: &base,
            head: &head,
        };
        assert!(change.amendments().is_empty());
    }

    #[test]
    fn a_decision_missing_at_the_base_is_compared_with_main() {
        let main = decisions(&[recorded("D-0001", None, "Amounts in cents.")]);
        let base = decisions(&[]);
        let same = decisions(&[recorded("D-0001", None, "Amounts in cents.")]);
        let changed = decisions(&[recorded("D-0001", None, "Amounts in mills.")]);
        let unchanged = Change {
            main: &main,
            base: &base,
            head: &same,
        };
        assert!(unchanged.amendments().is_empty());
        let amended = Change {
            main: &main,
            base: &base,
            head: &changed,
        };
        assert_eq!(amended_ids(&amended), ["D-0001"]);
    }

    fn refusals_of(
        main: &[RecordedDecision],
        base: &[RecordedDecision],
        head: RecordedDecision,
        description: &Description,
    ) -> Vec<AmendmentRefusal> {
        let main = decisions(main);
        let base = decisions(base);
        let head = decisions(&[head]);
        let change = Change {
            main: &main,
            base: &base,
            head: &head,
        };
        let amendments = change.amendments();
        assert_eq!(amendments.len(), 1);
        amendments[0].refusals(description)
    }

    #[test]
    fn an_amendment_dated_and_named_is_accepted() {
        let before = recorded("D-0001", None, "Cents.");
        assert!(
            refusals_of(
                &[before.clone()],
                &[before],
                recorded("D-0001", Some("2026-12-21"), "Mills."),
                &naming("D-0001")
            )
            .is_empty()
        );
    }

    #[test]
    fn an_amendment_without_a_day_or_a_name_is_refused_for_both() {
        let before = recorded("D-0001", None, "Cents.");
        assert_eq!(
            refusals_of(
                &[before.clone()],
                &[before],
                recorded("D-0001", None, "Mills."),
                &naming("None.")
            ),
            [AmendmentRefusal::Undated, AmendmentRefusal::Unnamed]
        );
    }

    #[test]
    fn an_amendment_that_keeps_the_day_of_main_is_refused() {
        let before = recorded("D-0001", Some("2026-12-10"), "Cents.");
        assert_eq!(
            refusals_of(
                &[before.clone()],
                &[before],
                recorded("D-0001", Some("2026-12-10"), "Mills."),
                &naming("D-0001")
            ),
            [AmendmentRefusal::DatedAsOnMain(day("2026-12-10"))]
        );
    }

    #[test]
    fn an_amendment_dated_before_the_wording_it_changes_is_refused() {
        let before = recorded("D-0001", Some("2026-12-10"), "Cents.");
        assert_eq!(
            refusals_of(
                &[before.clone()],
                &[before],
                recorded("D-0001", Some("2026-12-09"), "Mills."),
                &naming("D-0001")
            ),
            [AmendmentRefusal::DatedBeforeTheWordingItChanges {
                amended: day("2026-12-09"),
                earlier: day("2026-12-10")
            }]
        );
        let never_amended = recorded("D-0001", None, "Cents.");
        assert_eq!(
            refusals_of(
                &[never_amended.clone()],
                &[never_amended],
                recorded("D-0001", Some("2026-11-30"), "Mills."),
                &naming("D-0001")
            ),
            [AmendmentRefusal::DatedBeforeTheWordingItChanges {
                amended: day("2026-11-30"),
                earlier: day("2026-12-01")
            }]
        );
    }

    #[test]
    fn a_second_amendment_on_the_day_of_one_still_under_review_below_it_is_accepted() {
        let on_main = recorded("D-0001", None, "Cents.");
        let amended_below = recorded("D-0001", Some("2026-12-21"), "Mills.");
        assert!(
            refusals_of(
                &[on_main],
                &[amended_below],
                recorded("D-0001", Some("2026-12-21"), "Tenths of mills."),
                &naming("D-0001")
            )
            .is_empty()
        );
    }

    #[test]
    fn each_refusal_says_what_to_do() {
        let base = Revision::parse("origin/main").unwrap();
        let d = id("D-0001");
        assert_eq!(
            AmendmentRefusal::Undated.message(&d, &base),
            "D-0001 is on the main branch and its `## Decision` section differs from the one at origin/main, so this change amends it: record the day of the amendment in an `amended` key (D-0042)"
        );
        assert_eq!(
            AmendmentRefusal::Unnamed.message(&d, &base),
            "D-0001 is on the main branch and its `## Decision` section differs from the one at origin/main, so this change amends it, but the pull request description does not name D-0001 under `## Decisions amended` (D-0042)"
        );
    }
}
