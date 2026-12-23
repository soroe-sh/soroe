use std::fmt;

use super::DecisionId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntentSection {
    Intent,
    DecisionsApplied,
    DecisionsAmended,
    OptionsDiscarded,
    ChoicesMadeAlone,
    Gates,
}

impl IntentSection {
    pub const IN_ORDER: [Self; 6] = [
        Self::Intent,
        Self::DecisionsApplied,
        Self::DecisionsAmended,
        Self::OptionsDiscarded,
        Self::ChoicesMadeAlone,
        Self::Gates,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Intent => "Intent",
            Self::DecisionsApplied => "Decisions applied",
            Self::DecisionsAmended => "Decisions amended",
            Self::OptionsDiscarded => "Options discarded",
            Self::ChoicesMadeAlone => "Choices made alone",
            Self::Gates => "Gates",
        }
    }
}

impl fmt::Display for IntentSection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.title())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenSection {
    pub title: String,
    pub content: String,
}

impl WrittenSection {
    pub fn new(title: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            content: content.into(),
        }
    }

    fn says_something(&self) -> bool {
        !self.content.trim().is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortfall {
    Missing(IntentSection),
    Empty(IntentSection),
}

impl Shortfall {
    pub fn section(self) -> IntentSection {
        match self {
            Self::Missing(section) | Self::Empty(section) => section,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Description {
    sections: Vec<WrittenSection>,
}

impl Description {
    pub fn new(sections: Vec<WrittenSection>) -> Self {
        Self { sections }
    }

    pub fn shortfalls(&self) -> Vec<Shortfall> {
        IntentSection::IN_ORDER
            .into_iter()
            .filter_map(|section| self.shortfall_of(section))
            .collect()
    }

    pub fn names_as_amended(&self, decision: &DecisionId) -> bool {
        self.written(IntentSection::DecisionsAmended)
            .is_some_and(|written| DecisionId::all_named_in(&written.content).contains(decision))
    }

    fn written(&self, section: IntentSection) -> Option<&WrittenSection> {
        self.sections
            .iter()
            .find(|written| written.title == section.title())
    }

    fn shortfall_of(&self, section: IntentSection) -> Option<Shortfall> {
        match self.written(section) {
            None => Some(Shortfall::Missing(section)),
            Some(written) if !written.says_something() => Some(Shortfall::Empty(section)),
            Some(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete() -> Vec<WrittenSection> {
        IntentSection::IN_ORDER
            .into_iter()
            .map(|section| WrittenSection::new(section.title(), "Something."))
            .collect()
    }

    fn without(title: &str) -> Vec<WrittenSection> {
        complete()
            .into_iter()
            .filter(|section| section.title != title)
            .collect()
    }

    #[test]
    fn the_six_sections_come_in_the_order_of_the_template() {
        let titles: Vec<&str> = IntentSection::IN_ORDER.map(IntentSection::title).to_vec();
        assert_eq!(
            titles,
            [
                "Intent",
                "Decisions applied",
                "Decisions amended",
                "Options discarded",
                "Choices made alone",
                "Gates"
            ]
        );
    }

    #[test]
    fn a_description_with_the_six_sections_filled_has_no_shortfall() {
        assert!(Description::new(complete()).shortfalls().is_empty());
    }

    #[test]
    fn extra_sections_are_allowed() {
        let mut sections = complete();
        sections.push(WrittenSection::new("Screenshots", ""));
        assert!(Description::new(sections).shortfalls().is_empty());
    }

    #[test]
    fn a_description_with_no_section_lacks_all_six_in_order() {
        assert_eq!(
            Description::default().shortfalls(),
            IntentSection::IN_ORDER.map(Shortfall::Missing)
        );
    }

    #[test]
    fn an_absent_section_is_missing() {
        assert_eq!(
            Description::new(without("Gates")).shortfalls(),
            [Shortfall::Missing(IntentSection::Gates)]
        );
    }

    #[test]
    fn a_section_with_only_blanks_is_empty_not_missing() {
        let mut sections = without("Options discarded");
        sections.push(WrittenSection::new("Options discarded", " \n\t\n"));
        assert_eq!(
            Description::new(sections).shortfalls(),
            [Shortfall::Empty(IntentSection::OptionsDiscarded)]
        );
    }

    #[test]
    fn shortfalls_follow_the_order_of_the_record_whatever_the_order_written() {
        let sections = vec![
            WrittenSection::new("Gates", ""),
            WrittenSection::new("Intent", ""),
        ];
        assert_eq!(
            Description::new(sections).shortfalls(),
            [
                Shortfall::Empty(IntentSection::Intent),
                Shortfall::Missing(IntentSection::DecisionsApplied),
                Shortfall::Missing(IntentSection::DecisionsAmended),
                Shortfall::Missing(IntentSection::OptionsDiscarded),
                Shortfall::Missing(IntentSection::ChoicesMadeAlone),
                Shortfall::Empty(IntentSection::Gates),
            ]
        );
    }

    #[test]
    fn a_title_must_match_exactly() {
        let sections = vec![WrittenSection::new("intent", "Something.")];
        assert_eq!(
            Description::new(sections).shortfalls()[0],
            Shortfall::Missing(IntentSection::Intent)
        );
    }

    #[test]
    fn the_first_section_with_a_title_is_the_one_that_counts() {
        let mut sections = without("Intent");
        sections.push(WrittenSection::new("Intent", ""));
        sections.push(WrittenSection::new("Intent", "Something."));
        assert_eq!(
            Description::new(sections).shortfalls(),
            [Shortfall::Empty(IntentSection::Intent)]
        );
    }

    #[test]
    fn a_decision_is_named_as_amended_only_under_its_own_heading() {
        let id = |text| DecisionId::parse(text).unwrap();
        let description = Description::new(vec![
            WrittenSection::new("Decisions applied", "D-0001"),
            WrittenSection::new("Decisions amended", "D-0042, to date the change."),
            WrittenSection::new("Decisions amended", "D-0007"),
        ]);
        assert!(description.names_as_amended(&id("D-0042")));
        assert!(!description.names_as_amended(&id("D-0001")));
        assert!(!description.names_as_amended(&id("D-0007")));
        assert!(!Description::default().names_as_amended(&id("D-0042")));
    }

    #[test]
    fn a_shortfall_names_its_section() {
        assert_eq!(
            Shortfall::Empty(IntentSection::Gates).section(),
            IntentSection::Gates
        );
        assert_eq!(IntentSection::Gates.to_string(), "Gates");
    }
}
