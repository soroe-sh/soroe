use serde_json::Map;
use serde_json::Value;
use soroe_core::domain::AtLeastOne;

use super::ToolResult;

pub struct Arguments<'a> {
    given: &'a Map<String, Value>,
}

impl<'a> Arguments<'a> {
    pub fn accepting(given: &'a Map<String, Value>, known: &[&str]) -> Result<Self, ToolResult> {
        let unknown: Vec<String> = given
            .keys()
            .filter(|name| !known.contains(&name.as_str()))
            .map(|name| format!("`{name}`"))
            .collect();
        if !unknown.is_empty() {
            return Err(ToolResult::refusal(format!(
                "Unknown argument {}. This tool takes {}.",
                unknown.join(", "),
                takes(known)
            )));
        }
        Ok(Self { given })
    }

    pub fn text(&self, name: &str) -> Result<&'a str, ToolResult> {
        self.optional_text(name)?
            .ok_or_else(|| ToolResult::refusal(format!("The argument `{name}` is missing.")))
    }

    pub fn optional_text(&self, name: &str) -> Result<Option<&'a str>, ToolResult> {
        match self.given.get(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(ToolResult::refusal(format!(
                "The argument `{name}` must be a string."
            ))),
        }
    }

    pub fn optional_texts(&self, name: &str) -> Result<Vec<&'a str>, ToolResult> {
        let not_a_list =
            || ToolResult::refusal(format!("The argument `{name}` must be a list of strings."));
        match self.given.get(name) {
            None => Ok(Vec::new()),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| item.as_str().ok_or_else(not_a_list))
                .collect(),
            Some(_) => Err(not_a_list()),
        }
    }

    pub fn texts(&self, name: &str) -> Result<AtLeastOne<&'a str>, ToolResult> {
        let not_a_list = || {
            ToolResult::refusal(format!(
                "The argument `{name}` must be a list of at least one string."
            ))
        };
        let items = match self.given.get(name) {
            None => {
                return Err(ToolResult::refusal(format!(
                    "The argument `{name}` is missing."
                )));
            }
            Some(Value::Array(items)) => items,
            Some(_) => return Err(not_a_list()),
        };
        let texts = items
            .iter()
            .map(|item| item.as_str().ok_or_else(not_a_list))
            .collect::<Result<Vec<&'a str>, ToolResult>>()?;
        AtLeastOne::from_vec(texts).ok_or_else(not_a_list)
    }
}

fn takes(known: &[&str]) -> String {
    match known {
        [] => "no argument".to_string(),
        _ => known
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<String>>()
            .join(", "),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn given(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }

    #[test]
    fn an_unknown_argument_is_refused_with_the_ones_the_tool_takes() {
        let map = given(json!({"path": "a"}));
        let refusal = Arguments::accepting(&map, &["paths"]).err().unwrap();
        assert!(refusal.is_error);
        assert_eq!(
            refusal.text,
            "Unknown argument `path`. This tool takes `paths`."
        );
        let refusal = Arguments::accepting(&map, &[]).err().unwrap();
        assert_eq!(
            refusal.text,
            "Unknown argument `path`. This tool takes no argument."
        );
    }

    #[test]
    fn a_text_must_be_a_string() {
        let map = given(json!({"id": 9}));
        let arguments = Arguments::accepting(&map, &["id"]).ok().unwrap();
        assert_eq!(
            arguments.text("id").unwrap_err().text,
            "The argument `id` must be a string."
        );
        let empty = Map::new();
        let arguments = Arguments::accepting(&empty, &["id"]).ok().unwrap();
        assert_eq!(
            arguments.text("id").unwrap_err().text,
            "The argument `id` is missing."
        );
        assert_eq!(arguments.optional_text("id").unwrap(), None);
    }

    #[test]
    fn texts_are_a_list_of_at_least_one_string() {
        let map = given(json!({"a": ["x", "y"], "b": [], "c": ["x", 1], "d": "x"}));
        let arguments = Arguments::accepting(&map, &["a", "b", "c", "d"])
            .ok()
            .unwrap();
        assert_eq!(arguments.texts("a").unwrap().as_slice(), ["x", "y"]);
        for name in ["b", "c", "d"] {
            assert!(arguments.texts(name).is_err(), "{name}");
        }
    }
}
