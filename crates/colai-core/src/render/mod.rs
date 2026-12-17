//! Renderers: turn a parsed [`Document`] into what each target app understands.

pub mod html;
mod table;
pub mod text;

use serde::{Deserialize, Serialize};

use crate::ast::{Document, parse};

/// What gets written to the clipboard. HTML always comes with a plain-text alternative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub plain: String,
    pub html: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Format {
    Html(HtmlOptions),
    Whatsapp(WhatsappOptions),
    Telegram(TelegramOptions),
    Plain,
    Passthrough,
}

/// Localised words some renderers have to emit. The core has no i18n of its own; the app
/// fills this from the Fluent catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    pub image: String,
}

impl Default for Labels {
    fn default() -> Self {
        Labels {
            image: "image".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeadingStyle {
    /// `<h1>`..`<h6>`.
    #[default]
    Native,
    /// A bold paragraph (for apps that render headings too big or drop them).
    Bold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HtmlTables {
    #[default]
    Html,
    /// Aligned text inside a monospace block.
    Monospace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NestedLists {
    #[default]
    Native,
    /// Nested items become indented lines inside the parent item.
    Flatten,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeStyle {
    /// `<pre><code>` / `<code>`.
    #[default]
    Pre,
    /// Monospace via inline `style`, with `<br>`/`&nbsp;`, for apps that strip `<pre>`.
    InlineStyled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HtmlOptions {
    pub headings: HeadingStyle,
    pub tables: HtmlTables,
    pub nested_lists: NestedLists,
    pub code: CodeStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextTables {
    /// Aligned columns inside a ```` ``` ```` block.
    #[default]
    Monospace,
    /// One `*header*: value` line per cell, rows separated by a blank line.
    KeyValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiteralMarkers {
    /// Swap literal `*` `_` `~` `` ` `` that WhatsApp could pair up for look-alikes
    /// (`∗` `ˍ` `∼` `ˋ`). Zero-width characters around the marker do **not** work: tested
    /// on WhatsApp Desktop (17/12/2026), it still formats `​*​x​*​`.
    #[default]
    Lookalike,
    /// Leave them as they are.
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WhatsappOptions {
    pub uppercase_headings: bool,
    pub tables: TextTables,
    pub literal_markers: LiteralMarkers,
}

/// Telegram: its own markers (`**bold**`, `__italic__`, `~~strike~~`, `` `code` ``,
/// ```` ```blocks``` ````), which Telegram turns into formatting when the message is sent,
/// plus the same content as HTML for Telegram builds that keep pasted formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TelegramOptions {
    pub uppercase_headings: bool,
    pub tables: TextTables,
    pub literal_markers: LiteralMarkers,
    /// Also offer the HTML version on the clipboard.
    pub rich_text: bool,
}

impl Default for TelegramOptions {
    fn default() -> Self {
        TelegramOptions {
            uppercase_headings: false,
            tables: TextTables::Monospace,
            literal_markers: LiteralMarkers::Lookalike,
            rich_text: true,
        }
    }
}

/// Parses and renders `text` with `format`.
pub fn convert(text: &str, format: &Format, labels: &Labels) -> Output {
    match format {
        Format::Passthrough => Output {
            plain: text.to_owned(),
            html: None,
        },
        _ => render(&parse(text), format, labels).unwrap_or_else(|| Output {
            plain: text.to_owned(),
            html: None,
        }),
    }
}

/// Renders an already parsed document. Returns `None` for [`Format::Passthrough`], which
/// needs the original text.
pub fn render(doc: &Document, format: &Format, labels: &Labels) -> Option<Output> {
    Some(match format {
        Format::Html(opts) => Output {
            plain: text::render(doc, text::Flavor::Plain, labels),
            html: Some(html::render(doc, opts, labels)),
        },
        Format::Whatsapp(opts) => Output {
            plain: text::render(doc, text::Flavor::Whatsapp(opts), labels),
            html: None,
        },
        Format::Telegram(opts) => Output {
            plain: text::render(doc, text::Flavor::Telegram(opts), labels),
            html: opts.rich_text.then(|| {
                // Telegram has no tables or headings: monospace blocks and bold lines.
                let html_opts = HtmlOptions {
                    headings: HeadingStyle::Bold,
                    tables: HtmlTables::Monospace,
                    ..HtmlOptions::default()
                };
                html::render(doc, &html_opts, labels)
            }),
        },
        Format::Plain => Output {
            plain: text::render(doc, text::Flavor::Plain, labels),
            html: None,
        },
        Format::Passthrough => return None,
    })
}
