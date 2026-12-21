use soroe_core::domain::{DecisionId, TicketId};

use super::html::Html;
use crate::addresses;

const FENCE: &str = "```";
const BULLETS: [&str; 3] = ["- ", "* ", "+ "];
const LENGTH_OF_AN_ID: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListKind {
    Bullets,
    Numbers,
}

impl ListKind {
    fn tag(self) -> &'static str {
        match self {
            Self::Bullets => "ul",
            Self::Numbers => "ol",
        }
    }
}

fn list_item(line: &str) -> Option<(ListKind, &str)> {
    let line = line.trim_start();
    if let Some(rest) = BULLETS.iter().find_map(|bullet| line.strip_prefix(bullet)) {
        return Some((ListKind::Bullets, rest));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = line.get(digits..)?.strip_prefix(". ")?;
    (digits > 0).then_some((ListKind::Numbers, rest))
}

fn heading(line: &str) -> Option<&str> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    let rest = line.get(hashes..)?.strip_prefix(' ')?;
    (hashes > 0).then_some(rest)
}

pub fn blocks(markdown: &str) -> Html {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut html = Html::default();
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        if line.trim().is_empty() {
            index += 1;
        } else if line.trim_start().starts_with(FENCE) {
            let code: Vec<&str> = lines[index + 1..]
                .iter()
                .take_while(|line| !line.trim_start().starts_with(FENCE))
                .copied()
                .collect();
            index += code.len() + 2;
            html.push(Html::element(
                "pre",
                &[],
                Html::element("code", &[], Html::text(&code.join("\n"))),
            ));
        } else if let Some(title) = heading(line) {
            index += 1;
            html.push(Html::element("h3", &[], inline(title)));
        } else if let Some((kind, _)) = list_item(line) {
            let (items, next) = list_from(&lines, index, kind);
            index = next;
            let items: Html = items
                .iter()
                .map(|item| Html::element("li", &[], inline(item)))
                .collect();
            html.push(Html::element(kind.tag(), &[], items));
        } else {
            let paragraph: Vec<&str> = lines[index..]
                .iter()
                .take_while(|line| {
                    !line.trim().is_empty()
                        && list_item(line).is_none()
                        && !line.trim_start().starts_with(FENCE)
                })
                .map(|line| line.trim())
                .collect();
            index += paragraph.len().max(1);
            html.push(Html::element("p", &[], inline(&paragraph.join(" "))));
        }
    }
    html
}

fn list_from(lines: &[&str], start: usize, kind: ListKind) -> (Vec<String>, usize) {
    let mut items: Vec<String> = Vec::new();
    let mut index = start;
    while let Some(line) = lines.get(index) {
        if line.trim().is_empty() {
            let next = lines[index..]
                .iter()
                .position(|line| !line.trim().is_empty())
                .map(|offset| index + offset);
            match next
                .and_then(|next| lines.get(next))
                .and_then(|line| list_item(line))
            {
                Some((next_kind, _)) if next_kind == kind => {
                    index = next.unwrap_or(index + 1);
                    continue;
                }
                _ => break,
            }
        }
        match (list_item(line), items.last_mut()) {
            (Some((item_kind, text)), _) if item_kind == kind => items.push(text.to_string()),
            (None, Some(previous))
                if !line.trim_start().starts_with(FENCE) && heading(line).is_none() =>
            {
                previous.push(' ');
                previous.push_str(line.trim());
            }
            _ => break,
        }
        index += 1;
    }
    (items, index)
}

pub fn inline(text: &str) -> Html {
    let pieces: Vec<&str> = text.split('`').collect();
    let balanced = pieces.len() % 2 == 1;
    let mut html = Html::default();
    for (position, piece) in pieces.iter().enumerate() {
        let is_code = position % 2 == 1;
        let is_last = position + 1 == pieces.len();
        if is_code && !(is_last && !balanced) {
            html.push(Html::element("code", &[], Html::text(piece)));
        } else {
            if is_code {
                html.push(Html::text("`"));
            }
            html.push(words(&without_link_targets(piece)));
        }
    }
    html
}

struct LinkScan {
    next_open: Vec<usize>,
    next_close: Vec<usize>,
    next_drop: Vec<usize>,
}

impl LinkScan {
    fn of(text: &str) -> Self {
        let bytes = text.as_bytes();
        let length = bytes.len();
        let mut next_open = vec![length; length + 2];
        let mut next_close = vec![length; length + 2];
        for index in (0..length).rev() {
            next_open[index] = if bytes[index] == b'[' {
                index
            } else {
                next_open[index + 1]
            };
            next_close[index] = if bytes[index] == b']' && bytes.get(index + 1) == Some(&b'(') {
                index
            } else {
                next_close[index + 1]
            };
        }
        let mut balance = Vec::with_capacity(length + 1);
        balance.push(0_i64);
        for byte in bytes {
            let step = match byte {
                b'(' => 1,
                b')' => -1,
                _ => 0,
            };
            balance.push(balance[balance.len() - 1] + step);
        }
        let mut next_drop = vec![length; length + 2];
        let mut smaller_later: Vec<usize> = Vec::new();
        for index in (0..=length).rev() {
            while smaller_later
                .last()
                .is_some_and(|later| balance[*later] >= balance[index])
            {
                smaller_later.pop();
            }
            next_drop[index] = smaller_later.last().copied().unwrap_or(length + 1);
            smaller_later.push(index);
        }
        Self {
            next_open,
            next_close,
            next_drop,
        }
    }
}

fn without_link_targets(text: &str) -> String {
    if !text.contains('[') {
        return text.to_string();
    }
    let scan = LinkScan::of(text);
    let length = text.len();
    let mut kept = String::with_capacity(length);
    let mut position = 0;
    while let Some(open) = Some(scan.next_open[position]).filter(|open| *open < length) {
        let label_end = scan.next_close[open + 1];
        let after_target = if label_end < length {
            scan.next_drop[label_end + 2]
        } else {
            length + 1
        };
        let is_a_link = after_target <= length && scan.next_open[open + 1] > label_end;
        if is_a_link {
            kept.push_str(&text[position..open]);
            kept.push_str(&text[open + 1..label_end]);
            position = after_target;
        } else {
            kept.push_str(&text[position..=open]);
            position = open + 1;
        }
    }
    kept.push_str(&text[position..]);
    kept
}

fn words(text: &str) -> Html {
    let mut html = Html::default();
    let mut plain_start = 0;
    let mut index = 0;
    while index < text.len() {
        let candidate = text.get(index..index + LENGTH_OF_AN_ID);
        let at_a_boundary = text[..index]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric())
            && text
                .get(index + LENGTH_OF_AN_ID..)
                .and_then(|after| after.chars().next())
                .is_none_or(|after| !after.is_alphanumeric());
        let link = candidate.filter(|_| at_a_boundary).and_then(|candidate| {
            DecisionId::parse(candidate)
                .map(|id| addresses::decision(&id))
                .or_else(|| TicketId::parse(candidate).map(|id| addresses::ticket(&id)))
                .map(|href| (candidate, href))
        });
        match link {
            Some((id, href)) => {
                html.push(Html::text(&text[plain_start..index]));
                html.push(Html::element(
                    "a",
                    &[("href", &href), ("class", "id")],
                    Html::text(id),
                ));
                index += LENGTH_OF_AN_ID;
                plain_start = index;
            }
            None => {
                index += text[index..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }
    html.push(Html::text(&text[plain_start..]));
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered(markdown: &str) -> String {
        blocks(markdown).into_string()
    }

    #[test]
    fn paragraphs_lists_and_code_become_their_elements() {
        assert_eq!(
            rendered(
                "One line\nand the next.\n\n- a\n- b\n  continued\n\n1. first\n2. second\n\n```rust\nlet x = 1 < 2;\n```\n\n### Small\n"
            ),
            "<p>One line and the next.</p><ul><li>a</li><li>b continued</li></ul><ol><li>first</li><li>second</li></ol><pre><code>let x = 1 &lt; 2;</code></pre><h3>Small</h3>"
        );
    }

    #[test]
    fn a_loose_list_stays_one_list() {
        assert_eq!(
            rendered("- a\n\n- b\n\nAfter."),
            "<ul><li>a</li><li>b</li></ul><p>After.</p>"
        );
    }

    #[test]
    fn a_fence_left_open_runs_to_the_end() {
        assert_eq!(rendered("```\ncode"), "<pre><code>code</code></pre>");
    }

    #[test]
    fn code_spans_and_ids_are_marked_and_everything_else_is_escaped() {
        assert_eq!(
            inline("See D-0009 and T-0013, not XD-0009 nor D-00091: `a<b>` & <script>")
                .into_string(),
            "See <a href=\"/decisions/D-0009\" class=\"id\">D-0009</a> and <a href=\"/tickets/T-0013\" class=\"id\">T-0013</a>, not XD-0009 nor D-00091: <code>a&lt;b&gt;</code> &amp; &lt;script&gt;"
        );
        assert_eq!(inline("a ` b").into_string(), "a ` b");
    }

    #[test]
    fn a_link_keeps_its_label_and_loses_its_target() {
        assert_eq!(
            inline("[D-0017](decisions/D-0017-x.md), [plain](http://e.example) [x]").into_string(),
            "<a href=\"/decisions/D-0017\" class=\"id\">D-0017</a>, plain [x]"
        );
    }

    #[test]
    fn a_link_target_with_parentheses_is_dropped_whole() {
        assert_eq!(
            inline("[click](javascript:alert(4)) after").into_string(),
            "click after"
        );
        assert_eq!(
            inline("See [Rust](https://en.wikipedia.org/wiki/Rust_(programming_language)), then D-0001.")
                .into_string(),
            "See Rust, then <a href=\"/decisions/D-0001\" class=\"id\">D-0001</a>."
        );
        assert_eq!(inline("[a](x(y(z)))) and [b](c)").into_string(), "a) and b");
    }

    #[test]
    fn a_link_whose_target_never_closes_stays_text() {
        assert_eq!(
            inline("[click](javascript:alert(4) and more").into_string(),
            "[click](javascript:alert(4) and more"
        );
        assert!(
            !inline("[click](javascript:alert(4))")
                .into_string()
                .contains("<a")
        );
    }

    #[test]
    fn hostile_link_lookalikes_render_in_linear_time() {
        let inputs = [
            "[x](".repeat(40_000),
            "[](".repeat(40_000),
            "[".repeat(40_000) + "](x",
        ];
        for input in inputs {
            let started = std::time::Instant::now();
            let html = inline(&input).into_string();
            let elapsed = started.elapsed();
            assert!(!html.is_empty());
            assert!(
                elapsed < std::time::Duration::from_secs(2),
                "{} bytes took {elapsed:?}",
                input.len()
            );
        }
    }

    #[test]
    fn text_outside_ascii_is_kept() {
        assert_eq!(inline("Café D-0001é").into_string(), "Café D-0001é");
        assert_eq!(
            inline("é D-0001").into_string(),
            "é <a href=\"/decisions/D-0001\" class=\"id\">D-0001</a>"
        );
    }
}
