use std::fmt;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Html(String);

impl Html {
    pub fn text(text: &str) -> Self {
        Self(escape(text))
    }

    pub fn markup(markup: &'static str) -> Self {
        Self(markup.to_string())
    }

    pub fn element(tag: &'static str, attributes: &[(&'static str, &str)], content: Html) -> Self {
        let mut markup = Self::opening(tag, attributes);
        markup.0.push_str(&content.0);
        markup.0.push_str(&format!("</{tag}>"));
        markup
    }

    pub fn void(tag: &'static str, attributes: &[(&'static str, &str)]) -> Self {
        Self::opening(tag, attributes)
    }

    fn opening(tag: &'static str, attributes: &[(&'static str, &str)]) -> Self {
        let mut markup = format!("<{tag}");
        for (name, value) in attributes {
            markup.push_str(&format!(" {name}=\"{}\"", escape(value)));
        }
        markup.push('>');
        Self(markup)
    }

    pub fn push(&mut self, more: Html) {
        self.0.push_str(&more.0);
    }

    pub fn and(mut self, more: Html) -> Self {
        self.push(more);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl FromIterator<Html> for Html {
    fn from_iter<I: IntoIterator<Item = Html>>(pieces: I) -> Self {
        let mut joined = Html::default();
        for piece in pieces {
            joined.push(piece);
        }
        joined
    }
}

impl fmt::Display for Html {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped_in_content_and_in_attributes() {
        let hostile = "<script>alert(\"x\")</script> & 'y'";
        let markup = Html::element(
            "a",
            &[("href", hostile), ("title", hostile)],
            Html::text(hostile),
        )
        .into_string();
        assert_eq!(
            markup,
            "<a href=\"&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; &#39;y&#39;\" title=\"&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; &#39;y&#39;\">&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; &#39;y&#39;</a>"
        );
    }

    #[test]
    fn pieces_join_in_order() {
        let joined: Html = ["a", "<b>"].into_iter().map(Html::text).collect();
        assert_eq!(joined.into_string(), "a&lt;b&gt;");
        assert!(Html::default().is_empty());
        assert_eq!(
            Html::void("input", &[("id", "x")])
                .and(Html::markup("<br>"))
                .to_string(),
            "<input id=\"x\"><br>"
        );
    }
}
