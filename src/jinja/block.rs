use super::token::JinjaBlockType;

/// Classify a Jinja statement's inner content into a block type.
///
/// # Examples
/// ```
/// use ymlfmt_rs::jinja::block::classify_block;
/// use ymlfmt_rs::jinja::token::JinjaBlockType;
///
/// assert_eq!(classify_block("if condition"), JinjaBlockType::BlockStart);
/// assert_eq!(classify_block("endif"), JinjaBlockType::BlockEnd);
/// assert_eq!(classify_block("else"), JinjaBlockType::BlockKeyword);
/// assert_eq!(classify_block("set x = 1"), JinjaBlockType::Standalone);
/// ```
pub fn classify_block(content: &str) -> JinjaBlockType {
    let trimmed = content.trim();
    let first_word = trimmed.split_whitespace().next().unwrap_or("");

    match first_word {
        // Block openers
        "if" | "for" | "block" | "macro" | "call" | "filter" | "raw" => JinjaBlockType::BlockStart,
        // Multiline set: `{% set x %}...{% endset %}` (no `=` sign)
        "set" if !trimmed.contains('=') => JinjaBlockType::BlockStart,

        // Block closers
        "endif" | "endfor" | "endblock" | "endmacro" | "endcall" | "endfilter" | "endraw"
        | "endset" => JinjaBlockType::BlockEnd,

        // Mid-block keywords
        "else" | "elif" | "except" => JinjaBlockType::BlockKeyword,

        // Everything else is standalone (set x = ..., do, include, import, extends, etc.)
        _ => JinjaBlockType::Standalone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_start() {
        assert_eq!(classify_block("if condition"), JinjaBlockType::BlockStart);
        assert_eq!(
            classify_block("for item in items"),
            JinjaBlockType::BlockStart
        );
        assert_eq!(classify_block("block content"), JinjaBlockType::BlockStart);
        assert_eq!(
            classify_block("macro my_macro(arg)"),
            JinjaBlockType::BlockStart
        );
        assert_eq!(
            classify_block("call my_macro()"),
            JinjaBlockType::BlockStart
        );
        assert_eq!(classify_block("filter upper"), JinjaBlockType::BlockStart);
        assert_eq!(classify_block("raw"), JinjaBlockType::BlockStart);
    }

    #[test]
    fn test_block_end() {
        assert_eq!(classify_block("endif"), JinjaBlockType::BlockEnd);
        assert_eq!(classify_block("endfor"), JinjaBlockType::BlockEnd);
        assert_eq!(classify_block("endblock"), JinjaBlockType::BlockEnd);
        assert_eq!(classify_block("endmacro"), JinjaBlockType::BlockEnd);
        assert_eq!(classify_block("endcall"), JinjaBlockType::BlockEnd);
        assert_eq!(classify_block("endfilter"), JinjaBlockType::BlockEnd);
        assert_eq!(classify_block("endraw"), JinjaBlockType::BlockEnd);
        assert_eq!(classify_block("endset"), JinjaBlockType::BlockEnd);
    }

    #[test]
    fn test_block_keyword() {
        assert_eq!(classify_block("else"), JinjaBlockType::BlockKeyword);
        assert_eq!(
            classify_block("elif other_condition"),
            JinjaBlockType::BlockKeyword
        );
    }

    #[test]
    fn test_standalone() {
        assert_eq!(classify_block("set x = 1"), JinjaBlockType::Standalone);
        assert_eq!(
            classify_block("include 'header.html'"),
            JinjaBlockType::Standalone
        );
        assert_eq!(
            classify_block("import 'macros.html' as m"),
            JinjaBlockType::Standalone
        );
        assert_eq!(
            classify_block("extends 'base.html'"),
            JinjaBlockType::Standalone
        );
        assert_eq!(
            classify_block("do items.append('item')"),
            JinjaBlockType::Standalone
        );
    }

    #[test]
    fn test_multiline_set_is_block_start() {
        // set without = is a multiline set block
        assert_eq!(classify_block("set my_var"), JinjaBlockType::BlockStart);
    }

    #[test]
    fn test_set_with_equals_is_standalone() {
        assert_eq!(
            classify_block("set x = 'value'"),
            JinjaBlockType::Standalone
        );
        assert_eq!(
            classify_block("set items = ['a', 'b']"),
            JinjaBlockType::Standalone
        );
    }
}
