//! Text renderers: WhatsApp syntax, Telegram syntax and plain text.
//!
//! All share the same layout (blocks separated by a blank line, list markers, quotes
//! with `> `); they differ in the inline markers and in how code and tables are shown.

use crate::ast::{Block, Document, Inline, LinkKind, List, plain_text};
use crate::render::html::is_safe_url;
use crate::render::table;
use crate::render::{Labels, LiteralMarkers, TelegramOptions, TextTables, WhatsappOptions};

#[derive(Debug, Clone, Copy)]
pub enum Flavor<'a> {
    Whatsapp(&'a WhatsappOptions),
    Telegram(&'a TelegramOptions),
    Plain,
}

#[derive(Debug, Clone, Copy)]
enum Style {
    Bold,
    Italic,
    Strike,
}

/// The options both chat flavors share.
#[derive(Debug, Clone, Copy)]
struct Chat {
    uppercase_headings: bool,
    tables: TextTables,
    literal_markers: LiteralMarkers,
}

const RULE: &str = "———";

/// Characters WhatsApp and Telegram never treat as formatting markers, used in place of literal ones.
fn lookalike(c: char) -> char {
    match c {
        '*' => '\u{2217}', // ∗ ASTERISK OPERATOR
        '_' => '\u{02CD}', // ˍ MODIFIER LETTER LOW MACRON
        '~' => '\u{223C}', // ∼ TILDE OPERATOR
        '`' => '\u{02CB}', // ˋ MODIFIER LETTER GRAVE ACCENT
        '|' => '\u{2223}', // ∣ DIVIDES
        c => c,
    }
}

pub fn render(doc: &Document, flavor: Flavor<'_>, labels: &Labels) -> String {
    Renderer { flavor, labels }.blocks(&doc.blocks, "\n\n")
}

struct Renderer<'a> {
    flavor: Flavor<'a>,
    labels: &'a Labels,
}

impl Renderer<'_> {
    fn chat(&self) -> Option<Chat> {
        match self.flavor {
            Flavor::Whatsapp(o) => Some(Chat {
                uppercase_headings: o.uppercase_headings,
                tables: o.tables,
                literal_markers: o.literal_markers,
            }),
            Flavor::Telegram(o) => Some(Chat {
                uppercase_headings: o.uppercase_headings,
                tables: o.tables,
                literal_markers: o.literal_markers,
            }),
            Flavor::Plain => None,
        }
    }

    fn marker(&self, style: Style) -> &'static str {
        match (self.flavor, style) {
            (Flavor::Telegram(_), Style::Bold) => "**",
            (Flavor::Telegram(_), Style::Italic) => "__",
            (Flavor::Telegram(_), Style::Strike) => "~~",
            (_, Style::Bold) => "*",
            (_, Style::Italic) => "_",
            (_, Style::Strike) => "~",
        }
    }

    fn blocks(&self, blocks: &[Block], sep: &str) -> String {
        blocks
            .iter()
            .map(|b| self.block(b))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(sep)
    }

    fn block(&self, block: &Block) -> String {
        match block {
            Block::Heading { content, .. } => match self.chat() {
                Some(o) => {
                    // Formatting inside a bold title would nest `*` markers: use the plain
                    // rendering (links still show their url) and bold the whole line.
                    let plain = Renderer {
                        flavor: Flavor::Plain,
                        labels: self.labels,
                    };
                    let mut title = plain.inlines(content).replace('\n', " ");
                    if o.uppercase_headings {
                        title = title.to_uppercase();
                    }
                    let mut out = String::new();
                    self.styled_str(Style::Bold, &title, &mut out, None);
                    out
                }
                None => self.inlines(content),
            },
            Block::Paragraph(content) => self.inlines(content),
            Block::List(list) => self.list(list),
            Block::CodeBlock { code, .. } => match self.flavor {
                Flavor::Whatsapp(_) | Flavor::Telegram(_) => format!("```\n{code}\n```"),
                Flavor::Plain => code.clone(),
            },
            Block::Quote(blocks) => {
                let inner = self.blocks(&flatten_quotes(blocks), "\n\n");
                inner
                    .lines()
                    .map(|l| {
                        if l.is_empty() {
                            ">".to_owned()
                        } else {
                            format!("> {l}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            Block::Table(t) => match self.chat().map(|o| o.tables) {
                Some(TextTables::Monospace) => format!("```\n{}\n```", table::monospace(t)),
                Some(TextTables::KeyValue) => self.key_value_table(t),
                None => table::monospace(t),
            },
            Block::Rule => RULE.to_owned(),
        }
    }

    fn key_value_table(&self, t: &crate::ast::Table) -> String {
        let headers: Vec<String> = (0..t.columns())
            .map(|i| t.header.get(i).map(|h| plain_text(h)).unwrap_or_default())
            .collect();
        t.rows
            .iter()
            .map(|row| {
                row.iter()
                    .enumerate()
                    .map(|(i, cell)| {
                        let value = self.inlines(cell);
                        let header = headers.get(i).map(|h| h.trim()).unwrap_or("");
                        if header.is_empty() {
                            value
                        } else {
                            let mut line = String::new();
                            self.styled_str(Style::Bold, header, &mut line, None);
                            line.push_str(": ");
                            line.push_str(&value);
                            line
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    fn list(&self, list: &List) -> String {
        let mut lines = Vec::new();
        for (i, item) in list.items.iter().enumerate() {
            let marker = match (item.task, list.start) {
                (Some(true), _) => "☑".to_owned(),
                (Some(false), _) => "☐".to_owned(),
                (None, Some(start)) => format!("{}.", start + i as u64),
                // Telegram shows "- " as typed; a bullet reads better there.
                (None, None) if matches!(self.flavor, Flavor::Telegram(_)) => "•".to_owned(),
                (None, None) => "-".to_owned(),
            };
            // Items are always tight: blocks of an item go on consecutive lines.
            let body = self.blocks(&item.blocks, "\n");
            let indent = " ".repeat(marker.chars().count() + 1);
            let mut body_lines = body.lines();
            match body_lines.next() {
                Some(first)
                    if !item
                        .blocks
                        .first()
                        .is_some_and(|b| matches!(b, Block::List(_))) =>
                {
                    lines.push(format!("{marker} {first}"));
                }
                Some(first) => {
                    lines.push(marker);
                    lines.push(format!("{indent}{first}"));
                }
                None => lines.push(marker),
            }
            for line in body_lines {
                lines.push(if line.is_empty() {
                    String::new()
                } else {
                    format!("{indent}{line}")
                });
            }
        }
        lines.join("\n")
    }

    fn inlines(&self, inlines: &[Inline]) -> String {
        let mut out = String::new();
        for (i, inline) in inlines.iter().enumerate() {
            let next = inlines.get(i + 1).and_then(first_char);
            self.inline(inline, &mut out, next);
        }
        out
    }

    fn inline(&self, inline: &Inline, out: &mut String, next: Option<char>) {
        match inline {
            Inline::Text(t) => self.text(t, out, next),
            Inline::Code(c) => match self.flavor {
                Flavor::Whatsapp(_) | Flavor::Telegram(_)
                    if !c.contains('`') && !c.trim().is_empty() =>
                {
                    out.push('`');
                    out.push_str(c);
                    out.push('`');
                }
                _ => out.push_str(c),
            },
            Inline::Strong(c) => self.styled(Style::Bold, c, out, next),
            Inline::Emph(c) => self.styled(Style::Italic, c, out, next),
            Inline::Strike(c) => self.styled(Style::Strike, c, out, next),
            Inline::Link { url, content, kind } => {
                let shown_url = url.strip_prefix("mailto:").unwrap_or(url);
                let label = plain_text(content);
                if !is_safe_url(url) {
                    // Never show `javascript:` & co. as something to copy or tap.
                    out.push_str(&self.inlines(content));
                } else if *kind == LinkKind::Autolink
                    || label == *url
                    || label == shown_url
                    || label.trim().is_empty()
                {
                    out.push_str(shown_url);
                } else {
                    out.push_str(&self.inlines(content));
                    out.push_str(" (");
                    out.push_str(shown_url);
                    out.push(')');
                }
            }
            Inline::Image { url, alt } => {
                out.push('[');
                out.push_str(&self.labels.image);
                if !alt.trim().is_empty() {
                    out.push_str(": ");
                    out.push_str(alt.trim());
                }
                out.push(']');
                if !url.is_empty() {
                    out.push(' ');
                    out.push_str(url);
                }
            }
            Inline::SoftBreak | Inline::HardBreak => out.push('\n'),
        }
    }

    fn styled(&self, style: Style, content: &[Inline], out: &mut String, next: Option<char>) {
        let inner = self.inlines(content);
        self.styled_str(style, &inner, out, next);
    }

    /// Wraps `inner` in the style's marker following the chat apps' rules: markers must
    /// sit at word boundaries (otherwise they are dropped, since the app wouldn't render
    /// them) and can't span lines or start/end with whitespace.
    fn styled_str(&self, style: Style, inner: &str, out: &mut String, next: Option<char>) {
        if self.chat().is_none() {
            out.push_str(inner);
            return;
        }
        let boundary_before = out.chars().last().is_none_or(|c| !c.is_alphanumeric());
        let boundary_after = next.is_none_or(|c| !c.is_alphanumeric());
        if !boundary_before || !boundary_after {
            out.push_str(inner);
            return;
        }
        for (i, line) in inner.split('\n').enumerate() {
            if i > 0 {
                out.push('\n');
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                out.push_str(line);
                continue;
            }
            let lead = &line[..line.len() - line.trim_start().len()];
            let trail = &line[line.trim_end().len()..];
            let marker = self.marker(style);
            out.push_str(lead);
            out.push_str(marker);
            out.push_str(trimmed);
            out.push_str(marker);
            out.push_str(trail);
        }
    }

    fn text(&self, t: &str, out: &mut String, next: Option<char>) {
        let escape = self
            .chat()
            .is_some_and(|o| o.literal_markers == LiteralMarkers::Lookalike);
        if !escape || !t.contains(['*', '_', '~', '`', '|']) {
            out.push_str(t);
            return;
        }
        let telegram = matches!(self.flavor, Flavor::Telegram(_));
        let chars: Vec<char> = t.chars().collect();
        for (i, &c) in chars.iter().enumerate() {
            if telegram && matches!(c, '*' | '_' | '~' | '|') {
                // Telegram only pairs doubled markers (`**`, `__`, `~~`, `||`): break
                // every run of two or more, keep single ones as typed.
                let doubled = chars.get(i + 1) == Some(&c)
                    || (i > 0 && chars[i - 1] == c)
                    || (i == 0 && out.ends_with(c))
                    || (i + 1 == chars.len() && next == Some(c));
                out.push(if doubled { lookalike(c) } else { c });
                continue;
            }
            if !matches!(c, '*' | '_' | '~' | '`') {
                out.push(c);
                continue;
            }
            let prev = if i == 0 {
                out.chars().last()
            } else {
                Some(chars[i - 1])
            };
            let after = chars.get(i + 1).copied().or(next);
            // Could WhatsApp read this as an opening or closing marker?
            let opener = prev.is_none_or(|p| !p.is_alphanumeric())
                && after.is_some_and(|a| !a.is_whitespace());
            let closer = prev.is_some_and(|p| !p.is_whitespace())
                && after.is_none_or(|a| !a.is_alphanumeric());
            if opener || closer {
                out.push(lookalike(c));
            } else {
                out.push(c);
            }
        }
    }
}

fn first_char(inline: &Inline) -> Option<char> {
    match inline {
        Inline::Text(t) => t.chars().next(),
        Inline::Code(_) => Some('`'),
        Inline::SoftBreak | Inline::HardBreak => Some('\n'),
        Inline::Image { .. } => Some('['),
        other => plain_text(std::slice::from_ref(other)).chars().next(),
    }
}

/// WhatsApp only has one level of quote; plain text keeps it simple too.
fn flatten_quotes(blocks: &[Block]) -> Vec<Block> {
    let mut out = Vec::new();
    for b in blocks {
        match b {
            Block::Quote(inner) => out.extend(flatten_quotes(inner)),
            other => out.push(other.clone()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::parse;

    fn tg(md: &str) -> String {
        render(
            &parse(md),
            Flavor::Telegram(&TelegramOptions::default()),
            &Labels::default(),
        )
    }

    #[test]
    fn telegram_uses_doubled_markers() {
        assert_eq!(tg("**a** _b_ ~~c~~ `d`"), "**a** __b__ ~~c~~ `d`");
        assert_eq!(tg("## Ação"), "**Ação**");
        assert_eq!(tg("- um\n- dois"), "• um\n• dois");
        assert_eq!(tg("1. um\n2. dois"), "1. um\n2. dois");
        assert_eq!(tg("```\nx = 1\n```"), "```\nx = 1\n```");
    }

    #[test]
    fn telegram_breaks_literal_doubled_markers_only() {
        // Single markers mean nothing to Telegram and stay as typed.
        assert_eq!(tg("2 * 3 = 6, snake_case"), "2 * 3 = 6, snake_case");
        // Runs that Telegram would pair up become look-alikes.
        assert_eq!(tg(r"a\*\*b\*\* and \_\_x\_\_"), "a∗∗b∗∗ and ˍˍxˍˍ");
        assert_eq!(tg("spoiler ||no||"), "spoiler ∣∣no∣∣");
    }

    #[test]
    fn telegram_offers_html_unless_turned_off() {
        let labels = Labels::default();
        let rich = crate::render::convert(
            "# T\n\n**b**",
            &crate::render::Format::Telegram(TelegramOptions::default()),
            &labels,
        );
        assert_eq!(rich.plain, "**T**\n\n**b**");
        let html = rich.html.expect("html");
        assert!(html.contains("<strong>b</strong>"), "{html}");
        assert!(!html.contains("<h1"), "{html}");
        let text_only = crate::render::convert(
            "**b**",
            &crate::render::Format::Telegram(TelegramOptions {
                rich_text: false,
                ..TelegramOptions::default()
            }),
            &labels,
        );
        assert_eq!(text_only.html, None);
    }

    fn wa(md: &str) -> String {
        render(
            &parse(md),
            Flavor::Whatsapp(&WhatsappOptions::default()),
            &Labels::default(),
        )
    }

    fn plain(md: &str) -> String {
        render(&parse(md), Flavor::Plain, &Labels::default())
    }

    #[test]
    fn whatsapp_inline_markers() {
        assert_eq!(wa("**a** _b_ ~~c~~ `d`"), "*a* _b_ ~c~ `d`");
        assert_eq!(wa("***both***"), "_*both*_");
    }

    #[test]
    fn intraword_emphasis_is_dropped() {
        assert_eq!(wa("pre**fixo** e **su**fixo"), "prefixo e sufixo");
    }

    #[test]
    fn emphasis_next_to_punctuation_is_kept() {
        assert_eq!(wa("(**ok**), \"*sim*\"."), "(*ok*), \"_sim_\".");
    }

    #[test]
    fn literal_markers_are_neutralised() {
        assert_eq!(wa(r"\*nota\* e 2 \* 3"), "∗nota∗ e 2 * 3");
        assert_eq!(wa("my_var_name"), "my_var_name");
    }

    #[test]
    fn headings_are_bold_lines() {
        assert_eq!(wa("# Título **x**\n\ntexto"), "*Título x*\n\ntexto");
        let o = WhatsappOptions {
            uppercase_headings: true,
            ..Default::default()
        };
        assert_eq!(
            render(&parse("## Ação"), Flavor::Whatsapp(&o), &Labels::default()),
            "*AÇÃO*"
        );
    }

    #[test]
    fn links() {
        assert_eq!(
            wa("[site](https://x.com) <https://y.com> [https://z.com](https://z.com)"),
            "site (https://x.com) https://y.com https://z.com"
        );
        assert_eq!(wa("<a@example.com>"), "a@example.com");
    }

    #[test]
    fn images_use_label() {
        let labels = Labels {
            image: "imagem".into(),
        };
        let out = render(&parse("![logo](https://x/l.png)"), Flavor::Plain, &labels);
        assert_eq!(out, "[imagem: logo] https://x/l.png");
    }

    #[test]
    fn nested_lists_and_tasks() {
        let md = "1. um\n2. dois\n   - a\n   - [x] b\n";
        assert_eq!(plain(md), "1. um\n2. dois\n   - a\n   ☑ b");
    }

    #[test]
    fn quotes_are_flattened() {
        assert_eq!(wa("> a\n>\n> > b"), "> a\n>\n> b");
    }

    #[test]
    fn code_block() {
        assert_eq!(wa("```py\nx = 1\n```"), "```\nx = 1\n```");
        assert_eq!(plain("```py\nx = 1\n```"), "x = 1");
    }

    #[test]
    fn key_value_tables() {
        let o = WhatsappOptions {
            tables: TextTables::KeyValue,
            ..Default::default()
        };
        let out = render(
            &parse("| Nome | Idade |\n|---|---|\n| Ana | 30 |\n| Bia | 25 |"),
            Flavor::Whatsapp(&o),
            &Labels::default(),
        );
        assert_eq!(out, "*Nome*: Ana\n*Idade*: 30\n\n*Nome*: Bia\n*Idade*: 25");
    }
}
