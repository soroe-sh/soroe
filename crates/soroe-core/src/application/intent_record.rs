use crate::domain::{Description, Shortfall};

use super::SourceUnavailable;

pub trait DescriptionSource {
    fn read(&self) -> Result<Description, SourceUnavailable>;
}

pub fn check_intent_record(
    source: &impl DescriptionSource,
) -> Result<Vec<Shortfall>, SourceUnavailable> {
    Ok(source.read()?.shortfalls())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{IntentSection, WrittenSection};

    struct InMemory(Description);

    impl DescriptionSource for InMemory {
        fn read(&self) -> Result<Description, SourceUnavailable> {
            Ok(self.0.clone())
        }
    }

    struct Unplugged;

    impl DescriptionSource for Unplugged {
        fn read(&self) -> Result<Description, SourceUnavailable> {
            Err(SourceUnavailable("the input is closed".to_string()))
        }
    }

    #[test]
    fn what_the_description_lacks_is_returned_in_the_order_of_the_record() {
        let description = Description::new(vec![
            WrittenSection::new("Intent", "A problem."),
            WrittenSection::new("Gates", " "),
        ]);

        assert_eq!(
            check_intent_record(&InMemory(description)),
            Ok(vec![
                Shortfall::Missing(IntentSection::DecisionsApplied),
                Shortfall::Missing(IntentSection::DecisionsAmended),
                Shortfall::Missing(IntentSection::OptionsDiscarded),
                Shortfall::Missing(IntentSection::ChoicesMadeAlone),
                Shortfall::Empty(IntentSection::Gates),
            ])
        );
    }

    #[test]
    fn a_source_that_cannot_be_read_is_an_error_not_a_shortfall() {
        assert_eq!(
            check_intent_record(&Unplugged),
            Err(SourceUnavailable("the input is closed".to_string()))
        );
    }
}
