use std::io::{self, Read};

use super::markdown_sections::sections_of;
use crate::application::{DescriptionSource, SourceUnavailable};
use crate::domain::Description;

pub struct TextDescription(String);

impl TextDescription {
    pub fn new(markdown: impl Into<String>) -> Self {
        Self(markdown.into())
    }
}

impl DescriptionSource for TextDescription {
    fn read(&self) -> Result<Description, SourceUnavailable> {
        Ok(Description::new(sections_of(&self.0)))
    }
}

pub struct StandardInput;

impl StandardInput {
    fn text_in(mut input: impl Read) -> Result<TextDescription, SourceUnavailable> {
        let mut markdown = String::new();
        input
            .read_to_string(&mut markdown)
            .map_err(|error| SourceUnavailable(format!("cannot read the description: {error}")))?;
        Ok(TextDescription::new(markdown))
    }
}

impl DescriptionSource for StandardInput {
    fn read(&self) -> Result<Description, SourceUnavailable> {
        Self::text_in(io::stdin().lock())?.read()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{IntentSection, Shortfall};

    #[test]
    fn a_text_is_read_as_the_sections_it_holds() {
        let description = TextDescription::new("## Intent\nA problem.\n")
            .read()
            .unwrap();

        let shortfalls = description.shortfalls();

        assert_eq!(shortfalls.len(), 5);
        assert!(!shortfalls.contains(&Shortfall::Missing(IntentSection::Intent)));
    }

    #[test]
    fn what_is_read_from_an_input_is_the_text_it_holds() {
        let text = StandardInput::text_in("## Gates\nGreen.\n".as_bytes()).unwrap();

        assert_eq!(text.0, "## Gates\nGreen.\n");
    }

    #[test]
    fn what_is_not_text_is_an_error_not_an_empty_description() {
        let text = StandardInput::text_in(&[0xff, 0xfe][..]);

        assert!(text.is_err());
    }
}
