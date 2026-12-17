//! No input may panic the parser, detector or any renderer.

use colai_core::{
    CodeStyle, Format, HeadingStyle, HtmlOptions, HtmlTables, Labels, NestedLists, TextTables,
    WhatsappOptions, convert, detect,
};
use proptest::prelude::*;

fn formats() -> Vec<Format> {
    vec![
        Format::Html(HtmlOptions::default()),
        Format::Html(HtmlOptions {
            headings: HeadingStyle::Bold,
            tables: HtmlTables::Monospace,
            nested_lists: NestedLists::Flatten,
            code: CodeStyle::InlineStyled,
        }),
        Format::Whatsapp(WhatsappOptions::default()),
        Format::Whatsapp(WhatsappOptions {
            uppercase_headings: true,
            tables: TextTables::KeyValue,
            ..Default::default()
        }),
        Format::Plain,
        Format::Passthrough,
    ]
}

/// Markdown-ish fragments glued together, to hit the interesting parser paths far more
/// often than uniformly random strings would.
fn markdownish() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just("# ".to_owned()),
        Just("## ".to_owned()),
        Just("**".to_owned()),
        Just("*".to_owned()),
        Just("_".to_owned()),
        Just("~~".to_owned()),
        Just("`".to_owned()),
        Just("```\n".to_owned()),
        Just("- ".to_owned()),
        Just("1. ".to_owned()),
        Just("  ".to_owned()),
        Just("    ".to_owned()),
        Just("> ".to_owned()),
        Just("| a | b |\n|---|:-:|\n".to_owned()),
        Just("| ".to_owned()),
        Just("[x](".to_owned()),
        Just(")".to_owned()),
        Just("![".to_owned()),
        Just("]".to_owned()),
        Just("<".to_owned()),
        Just(">".to_owned()),
        Just("&".to_owned()),
        Just("\n".to_owned()),
        Just("\n\n".to_owned()),
        Just("- [ ] ".to_owned()),
        Just("---\n".to_owned()),
        Just("\\".to_owned()),
        Just("é李😀".to_owned()),
        Just("\u{200B}".to_owned()),
        Just("\t".to_owned()),
        Just("\r\n".to_owned()),
        "[a-zA-Z0-9 ]{0,8}",
    ];
    prop::collection::vec(piece, 0..60).prop_map(|v| v.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn markdownish_never_panics(text in markdownish()) {
        let _ = detect(&text);
        for f in formats() {
            let out = convert(&text, &f, &Labels::default());
            if let Some(html) = out.html {
                prop_assert!(!html.contains("<script"));
                prop_assert!(!html.to_ascii_lowercase().contains("javascript:"));
            }
        }
    }

    #[test]
    fn arbitrary_strings_never_panic(text in any::<String>()) {
        let _ = detect(&text);
        for f in formats() {
            let _ = convert(&text, &f, &Labels::default());
        }
    }
}
