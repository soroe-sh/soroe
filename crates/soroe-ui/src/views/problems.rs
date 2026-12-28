use soroe_core::application::Report;

use super::html::Html;
use super::parts::paragraph;
use super::{Page, Section, View};
use crate::addresses;

pub const SECTION: Section = Section {
    label: "Problems",
    initial: "P",
    address: addresses::PROBLEMS,
};

pub struct Problems;

impl Page for Problems {
    fn section(&self) -> Section {
        SECTION
    }

    fn answer(&self, path: &str, report: &Report) -> Option<View> {
        (path == addresses::PROBLEMS).then(|| View {
            title: "Problems".to_string(),
            content: listed(report),
        })
    }
}

fn listed(report: &Report) -> Html {
    if report.is_clean() {
        return paragraph("The knowledge holds together: soroe check finds no problem.");
    }
    let findings: Html = report
        .findings
        .iter()
        .map(|finding| {
            Html::element(
                "li",
                &[],
                Html::element(
                    "code",
                    &[("class", "location")],
                    Html::text(&format!("{}:{}", finding.path.display(), finding.line)),
                )
                .and(Html::text(&format!(": {}", finding.message))),
            )
        })
        .collect();
    paragraph(
        "Each problem is given as soroe check gives it: the file, the line and what is wrong.",
    )
    .and(Html::element("ol", &[("class", "findings")], findings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{HOSTILE, HOSTILE_ESCAPED, sound, with_problems};

    #[test]
    fn every_finding_is_listed_as_soroe_check_gives_it() {
        let html = Problems
            .answer("/problems", &with_problems())
            .unwrap()
            .content
            .into_string();
        assert!(html.contains(&format!(
            "<li><code class=\"location\">docs/decisions/notes.txt:1</code>: only Markdown {HOSTILE_ESCAPED}</li>"
        )));
        assert!(!html.contains(HOSTILE));
    }

    #[test]
    fn clean_knowledge_has_no_problem_to_list() {
        let html = Problems
            .answer("/problems", &sound())
            .unwrap()
            .content
            .into_string();
        assert!(html.contains("finds no problem"));
    }
}
