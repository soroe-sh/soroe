mod board;
mod decision;
mod decisions;
mod gates;
pub mod html;
#[cfg(test)]
pub mod in_memory;
pub mod layout;
mod parts;
mod problems;
mod prose;
mod scopes;
mod ticket;

use soroe_core::application::Report;

use html::Html;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    pub label: &'static str,
    pub initial: &'static str,
    pub address: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub title: String,
    pub content: Html,
}

pub trait Page: Sync {
    fn section(&self) -> Section;

    fn answer(&self, path: &str, report: &Report) -> Option<View>;
}

pub fn pages() -> Vec<Box<dyn Page>> {
    vec![
        Box::new(board::Board),
        Box::new(ticket::TicketPage),
        Box::new(decisions::Decisions),
        Box::new(decision::DecisionPage),
        Box::new(gates::Gates),
        Box::new(scopes::Scopes),
        Box::new(problems::Problems),
    ]
}

pub fn sections_of(pages: &[Box<dyn Page>]) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for page in pages {
        let section = page.section();
        if !sections.contains(&section) {
            sections.push(section);
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_section_is_listed_once_in_the_order_of_the_pages() {
        let labels: Vec<&str> = sections_of(&pages())
            .iter()
            .map(|section| section.label)
            .collect();
        assert_eq!(
            labels,
            ["Board", "Decisions", "Gates", "Scopes", "Problems"]
        );
    }
}
