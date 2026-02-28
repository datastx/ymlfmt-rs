use crate::config::YmlfmtConfig;
use crate::error::Result;
use crate::jinja;
use crate::yaml;

/// The result of formatting a single string.
#[derive(Debug)]
pub struct FormatResult {
    /// The formatted output string.
    pub output: String,
    /// Whether the output differs from the input.
    pub changed: bool,
}

/// Format a YAML+Jinja string through the 4-stage pipeline.
///
/// 1. Extract Jinja tags and replace with placeholders
/// 2. Format the clean YAML
/// 3. Format each Jinja tag
/// 4. Reinsert formatted Jinja into the formatted YAML
pub fn format_string(input: &str, config: &YmlfmtConfig) -> Result<FormatResult> {
    // Stage 1: Extract Jinja → placeholders
    let (clean_yaml, placeholder_map) = jinja::extractor::extract(input)?;

    // Stage 2: Format the clean YAML
    let formatted_yaml = yaml::formatter::format(&clean_yaml, config)?;

    // Stage 3: Format each Jinja tag
    let formatted_map = jinja::formatter::format_tags(&placeholder_map, config)?;

    // Stage 4: Reinsert formatted Jinja
    let output = jinja::extractor::reinsert(&formatted_yaml, &formatted_map);

    let changed = output != input;

    Ok(FormatResult { output, changed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pipeline_plain_yaml() {
        let config = YmlfmtConfig::default();
        let input = "key: value\nother:  thing\n";
        let result = format_string(input, &config).unwrap();
        assert_eq!(result.output, "key: value\nother: thing\n");
        assert!(result.changed);
    }

    #[test]
    fn test_pipeline_already_formatted() {
        let config = YmlfmtConfig::default();
        let input = "key: value\n";
        let result = format_string(input, &config).unwrap();
        assert_eq!(result.output, "key: value\n");
        assert!(!result.changed);
    }

    #[test]
    fn test_pipeline_with_jinja_expression() {
        let config = YmlfmtConfig::default();
        let input = "key: {{ ref('model') }}\n";
        let result = format_string(input, &config).unwrap();
        assert_eq!(result.output, "key: {{ ref(\"model\") }}\n");
    }

    #[test]
    fn test_pipeline_with_jinja_statement() {
        let config = YmlfmtConfig::default();
        let input = "{%  if  condition  %}\nkey: value\n{%  endif  %}\n";
        let result = format_string(input, &config).unwrap();
        assert_eq!(
            result.output,
            "{% if condition %}\nkey: value\n{% endif %}\n"
        );
    }

    #[test]
    fn test_pipeline_dbt_schema() {
        let config = YmlfmtConfig::default();
        let input = r#"version: 2
models:
  - name: {{ model_name }}
    description:  "{{ doc('model_desc') }}"
    columns:
      {% for col in columns %}
      - name: {{col.name}}
        tests:
          - not_null
      {% endfor %}
"#;
        let result = format_string(input, &config).unwrap();

        // Check that Jinja expressions are formatted
        assert!(result.output.contains("{{ model_name }}"));
        assert!(result.output.contains(r#"{{ doc("model_desc") }}"#));
        assert!(result.output.contains("{{ col.name }}"));
        // Check that YAML is formatted
        assert!(result.output.contains("description: "));
    }

    #[test]
    fn test_pipeline_idempotent() {
        let config = YmlfmtConfig::default();
        let input = r#"version: 2
models:
  - name: {{ ref('my_model') }}
    config:
      materialized: "{{ var('mat', 'table') }}"
"#;
        let first = format_string(input, &config).unwrap();
        let second = format_string(&first.output, &config).unwrap();
        assert_eq!(first.output, second.output, "Formatting is not idempotent");
    }

    #[test]
    fn test_pipeline_with_filters() {
        let config = YmlfmtConfig::default();
        let input = "key: {{ name|upper }}\n";
        let result = format_string(input, &config).unwrap();
        assert_eq!(result.output, "key: {{ name | upper }}\n");
    }

    #[test]
    fn test_pipeline_whitespace_control() {
        let config = YmlfmtConfig::default();
        let input = "{%- if x -%}\nvalue\n{%- endif -%}\n";
        let result = format_string(input, &config).unwrap();
        assert!(result.output.contains("{%- if x -%}"));
        assert!(result.output.contains("{%- endif -%}"));
    }

    #[test]
    fn test_pipeline_comment_tag() {
        let config = YmlfmtConfig::default();
        let input = "{#  this is a comment  #}\nkey: value\n";
        let result = format_string(input, &config).unwrap();
        assert!(result.output.contains("{# this is a comment #}"));
    }
}
