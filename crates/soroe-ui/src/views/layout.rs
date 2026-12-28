use super::html::Html;
use super::{Section, View};
use crate::addresses;

struct NavigationControl {
    id: &'static str,
    name: &'static str,
}

const COLLAPSE: NavigationControl = NavigationControl {
    id: "collapse-navigation",
    name: "Collapse the navigation",
};

const SHOW: NavigationControl = NavigationControl {
    id: "show-navigation",
    name: "Show the navigation",
};

impl NavigationControl {
    fn checkbox(&self) -> Html {
        Html::void(
            "input",
            &[
                ("type", "checkbox"),
                ("id", self.id),
                ("class", self.id),
                ("aria-label", self.name),
            ],
        )
    }

    fn label(&self) -> Html {
        Html::element(
            "label",
            &[
                ("for", self.id),
                ("class", &format!("toggle {}-label", self.id)),
                ("aria-hidden", "true"),
            ],
            Html::element("span", &[("class", "toggle-icon")], Html::text("☰")),
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub sections: &'a [Section],
    pub current: Option<Section>,
    pub problems: usize,
}

pub fn document(frame: Frame<'_>, view: &View) -> String {
    let head = Html::markup(
        "<meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><meta name=\"color-scheme\" content=\"light dark\">",
    )
    .and(Html::element(
        "title",
        &[],
        Html::text(&format!("{} · soroe", view.title)),
    ))
    .and(Html::void(
        "link",
        &[("rel", "stylesheet"), ("href", addresses::STYLESHEET)],
    ))
    .and(Html::void(
        "link",
        &[
            ("rel", "icon"),
            ("href", addresses::ICON),
            ("type", "image/svg+xml"),
        ],
    ));
    let body = Html::element(
        "a",
        &[("class", "skip"), ("href", "#main")],
        Html::text("Skip to the content"),
    )
    .and(COLLAPSE.checkbox())
    .and(SHOW.checkbox())
    .and(Html::element(
        "div",
        &[("class", "frame")],
        rail(frame).and(main(frame, view)),
    ));
    let document = Html::markup("<!DOCTYPE html>").and(Html::element(
        "html",
        &[("lang", "en")],
        Html::element("head", &[], head).and(Html::element("body", &[], body)),
    ));
    document.into_string()
}

fn rail(frame: Frame<'_>) -> Html {
    let toggles = COLLAPSE.label().and(SHOW.label());
    let current = frame.current.map_or_else(Html::default, |section| {
        Html::text(" ").and(Html::element(
            "span",
            &[("class", "current-section")],
            Html::element("span", &[("aria-hidden", "true")], Html::text("/ "))
                .and(Html::text(section.label)),
        ))
    });
    let brand = Html::element(
        "p",
        &[("class", "brand")],
        Html::element("a", &[("href", addresses::BOARD)], Html::text("soroe")).and(current),
    );
    let entries: Html = frame
        .sections
        .iter()
        .map(|section| {
            let is_current = frame.current == Some(*section);
            let mut attributes: Vec<(&'static str, &str)> = vec![("href", section.address)];
            if is_current {
                attributes.push(("aria-current", "page"));
            }
            let content = Html::element(
                "span",
                &[("class", "initial"), ("aria-hidden", "true")],
                Html::text(section.initial),
            )
            .and(Html::text(" "))
            .and(Html::element(
                "span",
                &[("class", "label")],
                Html::text(section.label),
            ));
            Html::element("li", &[], Html::element("a", &attributes, content))
        })
        .collect();
    Html::element(
        "header",
        &[("class", "rail")],
        Html::element("div", &[("class", "bar")], toggles.and(brand)).and(Html::element(
            "nav",
            &[("aria-label", "Sections")],
            Html::element("ul", &[], entries),
        )),
    )
}

fn main(frame: Frame<'_>, view: &View) -> Html {
    let alert = match frame.problems {
        0 => Html::default(),
        count => {
            let problems = if count == 1 {
                "1 problem".to_string()
            } else {
                format!("{count} problems")
            };
            Html::element(
                "div",
                &[("class", "alert"), ("role", "note")],
                Html::element(
                    "p",
                    &[],
                    Html::element("span", &[("aria-hidden", "true")], Html::text("▲ "))
                        .and(Html::element(
                            "strong",
                            &[],
                            Html::text(&format!("The knowledge has {problems}.")),
                        ))
                        .and(Html::text(
                            " This page shows what could be read, which may be incomplete. ",
                        ))
                        .and(Html::element(
                            "a",
                            &[("href", addresses::PROBLEMS)],
                            Html::text("See the problems"),
                        ))
                        .and(Html::text(".")),
                ),
            )
        }
    };
    Html::element(
        "main",
        &[("id", "main"), ("tabindex", "-1")],
        alert
            .and(Html::element("h1", &[], Html::text(&view.title)))
            .and(view.content.clone()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{HOSTILE, HOSTILE_ESCAPED};
    use crate::views::{pages, sections_of};

    fn page(current: Option<usize>, problems: usize, title: &str) -> String {
        let sections = sections_of(&pages());
        let frame = Frame {
            sections: &sections,
            current: current.map(|index| sections[index]),
            problems,
        };
        document(
            frame,
            &View {
                title: title.to_string(),
                content: Html::text("content"),
            },
        )
    }

    #[test]
    fn a_page_has_one_heading_landmarks_a_skip_link_and_its_own_resources_only() {
        let html = page(Some(0), 0, "Board");
        assert!(html.starts_with("<!DOCTYPE html><html lang=\"en\">"));
        assert_eq!(html.matches("<h1").count(), 1);
        for expected in [
            "<a class=\"skip\" href=\"#main\">",
            "<main id=\"main\" tabindex=\"-1\">",
            "<nav aria-label=\"Sections\">",
            "<header class=\"rail\">",
            "<link rel=\"stylesheet\" href=\"/style.css\">",
            "<title>Board · soroe</title>",
        ] {
            assert!(html.contains(expected), "{expected} is not in {html}");
        }
        assert!(!html.contains("<script"));
        assert!(!html.contains("http"));
        assert!(!html.contains("style=\""));
    }

    #[test]
    fn the_open_section_is_marked_in_the_navigation_and_in_the_bar() {
        let html = page(Some(1), 0, "Decisions");
        assert_eq!(html.matches("aria-current=\"page\"").count(), 1);
        assert!(html.contains("<a href=\"/decisions\" aria-current=\"page\">"));
        assert!(html.contains(
            "soroe</a> <span class=\"current-section\"><span aria-hidden=\"true\">/ </span>Decisions</span>"
        ));
        assert!(!page(None, 0, "Nothing").contains("aria-current"));
    }

    #[test]
    fn each_navigation_control_is_named_once_and_says_what_it_does() {
        let html = page(Some(0), 0, "Board");
        for (control, name) in [
            ("collapse-navigation", "Collapse the navigation"),
            ("show-navigation", "Show the navigation"),
        ] {
            assert!(
                html.contains(&format!(
                    "<input type=\"checkbox\" id=\"{control}\" class=\"{control}\" aria-label=\"{name}\">"
                )),
                "{html}"
            );
            assert!(
                html.contains(&format!(
                    "<label for=\"{control}\" class=\"toggle {control}-label\" aria-hidden=\"true\">"
                )),
                "{html}"
            );
            assert_eq!(html.matches(name).count(), 1, "{name}");
        }
        assert!(!html.contains("visually-hidden"), "{html}");
    }

    #[test]
    fn the_navigation_reads_as_words_without_the_stylesheet() {
        let html = page(Some(0), 0, "Board");
        assert!(html.contains(
            "<span class=\"initial\" aria-hidden=\"true\">B</span> <span class=\"label\">Board</span>"
        ));
    }

    #[test]
    fn every_page_says_when_the_knowledge_has_problems() {
        assert!(!page(Some(0), 0, "Board").contains("class=\"alert\""));
        let html = page(Some(0), 2, "Board");
        assert!(html.contains("The knowledge has 2 problems."));
        assert!(html.contains("<a href=\"/problems\">See the problems</a>"));
        assert!(page(Some(0), 1, "Board").contains("The knowledge has 1 problem."));
    }

    #[test]
    fn the_title_is_escaped_in_the_heading_and_in_the_tab() {
        let html = page(None, 0, HOSTILE);
        assert!(!html.contains(HOSTILE));
        assert_eq!(html.matches(HOSTILE_ESCAPED).count(), 2);
    }
}
