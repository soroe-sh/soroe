use soroe_core::application::{KnowledgeSource, check};

use crate::addresses;
use crate::http::{CSS, HTML, Response, SVG, Status};
use crate::views::html::Html;
use crate::views::layout::{Frame, document};
use crate::views::{Page, Section, View, pages, sections_of};

const STYLESHEET: &str = include_str!("../assets/style.css");
const ICON: &str = include_str!("../assets/icon.svg");

pub struct Site<'a, S> {
    source: &'a S,
    pages: Vec<Box<dyn Page>>,
    sections: Vec<Section>,
}

impl<'a, S: KnowledgeSource> Site<'a, S> {
    pub fn over(source: &'a S) -> Self {
        let pages = pages();
        let sections = sections_of(&pages);
        Self {
            source,
            pages,
            sections,
        }
    }

    pub fn answer(&self, path: &str) -> Response {
        match path {
            addresses::STYLESHEET => return Response::new(Status::Ok, CSS, STYLESHEET),
            addresses::ICON => return Response::new(Status::Ok, SVG, ICON),
            _ => {}
        }
        let report = match check(self.source) {
            Ok(report) => report,
            Err(unavailable) => {
                let view = View {
                    title: "The repository cannot be read".to_string(),
                    content: Html::element(
                        "p",
                        &[],
                        Html::text(&format!(
                            "soroe could not read the knowledge: {unavailable}. Nothing is shown until it can."
                        )),
                    ),
                };
                return self.page(Status::InternalError, None, 0, &view);
            }
        };
        let problems = report.findings.len();
        for page in &self.pages {
            if let Some(view) = page.answer(path, &report) {
                return self.page(Status::Ok, Some(page.section()), problems, &view);
            }
        }
        let view = View {
            title: "Nothing at this address".to_string(),
            content: Html::element(
                "p",
                &[],
                Html::text("No page answers ")
                    .and(Html::element("code", &[], Html::text(path)))
                    .and(Html::text(
                        ". The item may not exist, or its file may not be readable. Choose a section in the navigation.",
                    )),
            ),
        };
        self.page(Status::NotFound, None, problems, &view)
    }

    fn page(
        &self,
        status: Status,
        current: Option<Section>,
        problems: usize,
        view: &View,
    ) -> Response {
        let frame = Frame {
            sections: &self.sections,
            current,
            problems,
        };
        Response::new(status, HTML, document(frame, view))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{
        HOSTILE, InMemory, Unplugged, reading_with_problems, sound_reading,
    };

    fn body(response: &Response) -> String {
        String::from_utf8(response.body.clone()).unwrap()
    }

    #[test]
    fn every_section_and_item_has_its_address() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        for (path, title) in [
            ("/", "<h1>Board</h1>"),
            ("/tickets/T-0001", "<h1>T-0001: Refunds</h1>"),
            ("/decisions", "<h1>Decisions</h1>"),
            ("/decisions/D-0001", "<h1>D-0001: Amounts in cents</h1>"),
            ("/gates", "<h1>Gates</h1>"),
            ("/scopes", "<h1>Scopes</h1>"),
            ("/problems", "<h1>Problems</h1>"),
        ] {
            let response = site.answer(path);
            assert_eq!(response.status, Status::Ok, "{path}");
            assert_eq!(response.content_type, "text/html; charset=utf-8");
            assert!(body(&response).contains(title), "{path}");
        }
    }

    #[test]
    fn a_ticket_page_belongs_to_the_board_and_a_decision_page_to_the_decisions() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        assert!(
            body(&site.answer("/tickets/T-0001")).contains("<a href=\"/\" aria-current=\"page\">")
        );
        assert!(
            body(&site.answer("/decisions/D-0001"))
                .contains("<a href=\"/decisions\" aria-current=\"page\">")
        );
    }

    #[test]
    fn the_stylesheet_and_the_icon_are_served_with_their_types() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        let stylesheet = site.answer("/style.css");
        assert_eq!(stylesheet.status, Status::Ok);
        assert_eq!(stylesheet.content_type, "text/css; charset=utf-8");
        assert!(body(&stylesheet).contains("prefers-color-scheme: dark"));
        assert_eq!(site.answer("/icon.svg").content_type, SVG);
    }

    #[test]
    fn an_unknown_address_is_a_404_page_with_the_navigation() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        for path in ["/nope", "/tickets/T-0099", "/decisions/D-9", "/style.css/"] {
            let response = site.answer(path);
            assert_eq!(response.status, Status::NotFound, "{path}");
            let html = body(&response);
            assert!(html.contains("<nav aria-label=\"Sections\">"));
            assert!(html.contains("Nothing at this address"));
        }
    }

    #[test]
    fn an_address_is_escaped_on_the_404_page() {
        let source = InMemory(sound_reading());
        let html = body(&Site::over(&source).answer(&format!("/{HOSTILE}")));
        assert!(!html.contains(HOSTILE));
    }

    #[test]
    fn knowledge_with_problems_still_shows_what_could_be_read() {
        let source = InMemory(reading_with_problems());
        let site = Site::over(&source);
        for path in ["/", "/decisions", "/decisions/D-0001", "/gates", "/scopes"] {
            let response = site.answer(path);
            assert_eq!(response.status, Status::Ok, "{path}");
            let html = body(&response);
            assert!(html.contains("The knowledge has 1 problem."), "{path}");
        }
        assert!(body(&site.answer("/decisions")).contains("Amounts in cents"));
        assert!(body(&site.answer("/problems")).contains("docs/decisions/notes.txt:1"));
    }

    #[test]
    fn a_source_that_cannot_be_read_gives_a_500_page_that_says_why() {
        let response = Site::over(&Unplugged).answer("/");
        assert_eq!(response.status, Status::InternalError);
        let html = body(&response);
        assert!(html.contains("the disk is gone"));
        assert!(html.contains("<nav aria-label=\"Sections\">"));
    }

    #[test]
    fn the_source_is_read_again_on_every_request() {
        struct Counting(std::cell::Cell<usize>);
        impl KnowledgeSource for Counting {
            fn read(
                &self,
            ) -> Result<soroe_core::application::Reading, soroe_core::application::SourceUnavailable>
            {
                self.0.set(self.0.get() + 1);
                Ok(sound_reading())
            }
        }
        let source = Counting(std::cell::Cell::new(0));
        let site = Site::over(&source);
        site.answer("/");
        site.answer("/gates");
        assert_eq!(source.0.get(), 2);
    }
}
