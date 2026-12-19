//! A tiny JSON object writer for audit before and after values (M1-10).
//! The audit writer still checks every value with SQLite's `json_valid`
//! and refuses secret-looking field names (decision 0004).

/// Builds one flat JSON object, field by field, in insertion order.
#[derive(Debug, Default)]
pub(crate) struct JsonObject {
    text: String,
}

impl JsonObject {
    /// An empty object.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Adds a text field.
    pub(crate) fn string(mut self, name: &str, value: &str) -> Self {
        let value = quote(value);
        self.push(name, &value);
        self
    }

    /// Adds a text field, or `null` for `None`.
    pub(crate) fn optional_string(self, name: &str, value: Option<&str>) -> Self {
        match value {
            Some(value) => self.string(name, value),
            None => self.raw(name, "null"),
        }
    }

    /// Adds a whole-number field.
    pub(crate) fn number(mut self, name: &str, value: i64) -> Self {
        let value = value.to_string();
        self.push(name, &value);
        self
    }

    /// Adds a field whose value is already JSON (an array or object built
    /// with this writer, or `null`).
    pub(crate) fn raw(mut self, name: &str, json: &str) -> Self {
        self.push(name, json);
        self
    }

    /// The finished object.
    pub(crate) fn finish(self) -> String {
        format!("{{{}}}", self.text)
    }

    fn push(&mut self, name: &str, value: &str) {
        if !self.text.is_empty() {
            self.text.push(',');
        }
        self.text.push_str(&quote(name));
        self.text.push(':');
        self.text.push_str(value);
    }
}

/// A JSON array of values that are already JSON.
pub(crate) fn array(items: &[String]) -> String {
    format!("[{}]", items.join(","))
}

/// A JSON string with every special character escaped.
pub(crate) fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            c if u32::from(c) < 0x20 => quoted.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn objects_are_valid_json_with_escapes() {
        let json = JsonObject::new()
            .string("name", "Barangay \"Sample\" \\ Ñ\n\u{1}")
            .number("year", 2027)
            .optional_string("before", None)
            .raw("list", &array(&["1".into(), "{}".into()]))
            .finish();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["name"], "Barangay \"Sample\" \\ Ñ\n\u{1}");
        assert_eq!(value["year"], 2027);
        assert!(value["before"].is_null());
        assert_eq!(value["list"][0], 1);
        assert_eq!(JsonObject::new().finish(), "{}");
    }
}
