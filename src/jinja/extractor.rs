use crate::error::{Result, YmlfmtError};
use crate::jinja::scanner;
use crate::jinja::token::JinjaTag;

const PLACEHOLDER_PREFIX: &str = "__YMLFMT_J";
const PLACEHOLDER_SUFFIX: &str = "__";

/// Maps placeholder IDs back to their Jinja tags.
#[derive(Debug, Clone)]
pub struct PlaceholderMap {
    entries: Vec<(String, JinjaTag)>,
}

impl Default for PlaceholderMap {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaceholderMap {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn insert(&mut self, placeholder: String, tag: JinjaTag) {
        self.entries.push((placeholder, tag));
    }

    pub fn iter(&self) -> std::slice::Iter<'_, (String, JinjaTag)> {
        self.entries.iter()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Get a mutable reference to the tag for a given placeholder.
    pub fn get_mut(&mut self, placeholder: &str) -> Option<&mut JinjaTag> {
        self.entries
            .iter_mut()
            .find(|(p, _)| p == placeholder)
            .map(|(_, tag)| tag)
    }
}

/// Generate a placeholder string for the given index.
fn make_placeholder(index: usize) -> String {
    format!("{}{:06}{}", PLACEHOLDER_PREFIX, index, PLACEHOLDER_SUFFIX)
}

/// Extract all Jinja tags from `input`, replacing them with YAML-safe placeholders.
/// Returns the "clean" YAML string and a PlaceholderMap for reinsertion.
pub fn extract(input: &str) -> Result<(String, PlaceholderMap)> {
    let tags = scanner::scan(input)?;

    if tags.is_empty() {
        return Ok((input.to_string(), PlaceholderMap::new()));
    }

    // Check for placeholder collisions
    if input.contains(PLACEHOLDER_PREFIX) {
        return Err(YmlfmtError::PlaceholderCollision);
    }

    let mut clean = String::with_capacity(input.len());
    let mut map = PlaceholderMap::new();
    let mut last_end = 0;

    for (i, tag) in tags.iter().enumerate() {
        // Append text between previous tag end and this tag start
        clean.push_str(&input[last_end..tag.span.start]);

        // Generate and insert placeholder
        let placeholder = make_placeholder(i);
        clean.push_str(&placeholder);
        map.insert(placeholder, tag.clone());

        last_end = tag.span.end;
    }

    // Append remaining text after the last tag
    clean.push_str(&input[last_end..]);

    Ok((clean, map))
}

/// Reinsert Jinja tags (original or formatted) into YAML, replacing placeholders.
pub fn reinsert(yaml: &str, map: &PlaceholderMap) -> String {
    let mut output = yaml.to_string();

    // Replace each placeholder with its tag's original text.
    // Process in reverse index order to avoid offset issues (though with fixed-width
    // placeholders this isn't strictly necessary).
    for (placeholder, tag) in map.iter().rev() {
        output = output.replace(placeholder.as_str(), &tag.original);
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_single_expression() {
        let input = "key: {{ value }}";
        let (clean, map) = extract(input).unwrap();
        assert_eq!(clean, "key: __YMLFMT_J000000__");
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn test_extract_multiple_tags() {
        let input = "{{ a }} and {{ b }}";
        let (clean, map) = extract(input).unwrap();
        assert_eq!(clean, "__YMLFMT_J000000__ and __YMLFMT_J000001__");
        assert_eq!(map.len(), 2);
    }

    #[test]
    fn test_roundtrip_extract_reinsert() {
        let input =
            "key: {{ ref('model') }}\n{% if condition %}\n  nested: {{ var('x') }}\n{% endif %}";
        let (clean, map) = extract(input).unwrap();
        let restored = reinsert(&clean, &map);
        assert_eq!(restored, input);
    }

    #[test]
    fn test_extract_no_jinja() {
        let input = "plain: yaml\nkey: value";
        let (clean, map) = extract(input).unwrap();
        assert_eq!(clean, input);
        assert!(map.is_empty());
    }

    #[test]
    fn test_extract_preserves_surrounding_text() {
        let input = "prefix_{{ var }}_suffix";
        let (clean, map) = extract(input).unwrap();
        assert_eq!(clean, "prefix___YMLFMT_J000000___suffix");
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn test_extract_statement_on_own_line() {
        let input = "{% if condition %}\nkey: value\n{% endif %}";
        let (clean, map) = extract(input).unwrap();
        assert!(clean.contains("__YMLFMT_J000000__"));
        assert!(clean.contains("key: value"));
        assert!(clean.contains("__YMLFMT_J000001__"));
        assert_eq!(map.len(), 2);
    }

    #[test]
    fn test_placeholder_collision_detected() {
        // Must have both a Jinja tag AND the placeholder pattern to trigger collision
        let input = "key: __YMLFMT_J000000__ and {{ var }}";
        let result = extract(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_roundtrip_dbt_style() {
        let input = r#"version: 2
models:
  - name: {{ model_name }}
    description: "{{ doc('desc') }}"
    columns:
      {% for col in columns %}
      - name: {{ col.name }}
      {% endfor %}
"#;
        let (clean, map) = extract(input).unwrap();
        let restored = reinsert(&clean, &map);
        assert_eq!(restored, input);
    }
}
