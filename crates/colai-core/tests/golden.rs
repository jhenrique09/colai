//! Golden tests: every fixture rendered with every profile variant, frozen with `insta`.
//!
//! Review changes with `cargo insta review` (or `INSTA_UPDATE=always cargo test` and
//! read the diff).

use colai_core::{
    CodeStyle, Format, HeadingStyle, HtmlOptions, HtmlTables, Labels, NestedLists, TelegramOptions,
    TextTables, WhatsappOptions, convert,
};

fn variants() -> Vec<(&'static str, Format)> {
    vec![
        ("html (default)", Format::Html(HtmlOptions::default())),
        (
            "html (bold headings, monospace tables, flatten, inline-styled code)",
            Format::Html(HtmlOptions {
                headings: HeadingStyle::Bold,
                tables: HtmlTables::Monospace,
                nested_lists: NestedLists::Flatten,
                code: CodeStyle::InlineStyled,
            }),
        ),
        (
            "whatsapp (default)",
            Format::Whatsapp(WhatsappOptions::default()),
        ),
        (
            "whatsapp (uppercase headings, key-value tables)",
            Format::Whatsapp(WhatsappOptions {
                uppercase_headings: true,
                tables: TextTables::KeyValue,
                ..Default::default()
            }),
        ),
        (
            "telegram (default)",
            Format::Telegram(TelegramOptions::default()),
        ),
        ("plain", Format::Plain),
    ]
}

#[test]
fn golden() {
    let labels = Labels {
        image: "imagem".into(),
    };
    insta::glob!("fixtures/*.md", |path| {
        let input = std::fs::read_to_string(path).unwrap();
        let mut snap = String::new();
        for (name, format) in variants() {
            let out = convert(&input, &format, &labels);
            if let Some(html) = &out.html {
                snap.push_str(&format!(
                    "===== {name} · html =====\n{}\n",
                    html.replace("><", ">\n<")
                ));
                snap.push_str(&format!(
                    "===== {name} · plain alternative =====\n{}\n",
                    out.plain
                ));
            } else {
                snap.push_str(&format!("===== {name} =====\n{}\n", out.plain));
            }
        }
        insta::assert_snapshot!(snap);
    });
}
