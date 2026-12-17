//! "Chat-safe" HTML: a small fragment with only basic tags, inline styles where needed,
//! every piece of text escaped and only safe link schemes.

use crate::ast::{Align, Block, Document, Inline, List, ListItem, Table};
use crate::render::table;
use crate::render::{CodeStyle, HeadingStyle, HtmlOptions, HtmlTables, Labels, NestedLists};

const MONO_FONT: &str = "Menlo,Consolas,'Courier New',monospace";
const CELL_STYLE: &str = "border:1px solid #d0d0d0;padding:4px 8px";

pub fn render(doc: &Document, opts: &HtmlOptions, labels: &Labels) -> String {
    let mut r = Renderer {
        opts,
        labels,
        out: String::new(),
    };
    r.blocks(&doc.blocks);
    r.out
}

struct Renderer<'a> {
    opts: &'a HtmlOptions,
    labels: &'a Labels,
    out: String,
}

impl Renderer<'_> {
    fn blocks(&mut self, blocks: &[Block]) {
        for b in blocks {
            self.block(b);
        }
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Heading { level, content } => match self.opts.headings {
                HeadingStyle::Native => {
                    let level = (*level).clamp(1, 6);
                    self.out.push_str(&format!("<h{level}>"));
                    self.inlines(content);
                    self.out.push_str(&format!("</h{level}>"));
                }
                HeadingStyle::Bold => {
                    self.out.push_str("<p><strong>");
                    self.inlines(content);
                    self.out.push_str("</strong></p>");
                }
            },
            Block::Paragraph(content) => {
                self.out.push_str("<p>");
                self.inlines(content);
                self.out.push_str("</p>");
            }
            Block::List(list) => self.list(list),
            Block::CodeBlock { code, .. } => self.code_block(code),
            Block::Quote(blocks) => {
                self.out.push_str("<blockquote>");
                self.blocks(blocks);
                self.out.push_str("</blockquote>");
            }
            Block::Table(t) => match self.opts.tables {
                HtmlTables::Html => self.table(t),
                HtmlTables::Monospace => self.code_block(&table::monospace(t)),
            },
            Block::Rule => self.out.push_str("<hr>"),
        }
    }

    fn code_block(&mut self, code: &str) {
        match self.opts.code {
            CodeStyle::Pre => {
                self.out.push_str("<pre><code>");
                self.out.push_str(&escape(code));
                self.out.push_str("</code></pre>");
            }
            CodeStyle::InlineStyled => {
                self.out.push_str(&format!(
                    "<div style=\"font-family:{MONO_FONT};background:#f4f4f4;padding:6px 8px;border-radius:4px\">"
                ));
                for (i, line) in code.split('\n').enumerate() {
                    if i > 0 {
                        self.out.push_str("<br>");
                    }
                    self.out.push_str(&preserve_spaces(&escape(line)));
                }
                self.out.push_str("</div>");
            }
        }
    }

    fn table(&mut self, t: &Table) {
        let cols = t.columns();
        self.out
            .push_str("<table style=\"border-collapse:collapse\"><thead><tr>");
        for i in 0..cols {
            self.cell("th", t.header.get(i), t.alignments.get(i).copied());
        }
        self.out.push_str("</tr></thead><tbody>");
        for row in &t.rows {
            self.out.push_str("<tr>");
            for i in 0..cols {
                self.cell("td", row.get(i), t.alignments.get(i).copied());
            }
            self.out.push_str("</tr>");
        }
        self.out.push_str("</tbody></table>");
    }

    fn cell(&mut self, tag: &str, content: Option<&Vec<Inline>>, align: Option<Align>) {
        let align = match align {
            Some(Align::Center) => ";text-align:center",
            Some(Align::Right) => ";text-align:right",
            Some(Align::Left) => ";text-align:left",
            _ => "",
        };
        self.out
            .push_str(&format!("<{tag} style=\"{CELL_STYLE}{align}\">"));
        if let Some(content) = content {
            self.inlines(content);
        }
        self.out.push_str(&format!("</{tag}>"));
    }

    fn list(&mut self, list: &List) {
        let tag = match list.start {
            Some(1) => "<ol>".to_owned(),
            Some(n) => format!("<ol start=\"{n}\">"),
            None => "<ul>".to_owned(),
        };
        self.out.push_str(&tag);
        for item in &list.items {
            self.out.push_str("<li>");
            self.item(item, 0);
            self.out.push_str("</li>");
        }
        self.out.push_str(if list.start.is_some() {
            "</ol>"
        } else {
            "</ul>"
        });
    }

    /// Item content without `<p>` around paragraphs (chat apps add big margins to them).
    fn item(&mut self, item: &ListItem, depth: usize) {
        match item.task {
            Some(true) => self.out.push_str("☑ "),
            Some(false) => self.out.push_str("☐ "),
            None => {}
        }
        let mut prev_inline = false;
        for block in &item.blocks {
            match block {
                Block::Paragraph(content) => {
                    if prev_inline {
                        self.out.push_str("<br>");
                    }
                    self.inlines(content);
                    prev_inline = true;
                }
                Block::List(nested) => {
                    match self.opts.nested_lists {
                        NestedLists::Native => self.list(nested),
                        NestedLists::Flatten => self.flat_list(nested, depth + 1),
                    }
                    prev_inline = self.opts.nested_lists == NestedLists::Flatten;
                }
                other => {
                    self.block(other);
                    prev_inline = false;
                }
            }
        }
    }

    /// Nested list as `<br>`-separated, `&nbsp;`-indented lines inside the parent item.
    fn flat_list(&mut self, list: &List, depth: usize) {
        for (i, item) in list.items.iter().enumerate() {
            self.out.push_str("<br>");
            self.out.push_str(&"&nbsp;".repeat(4 * depth));
            match list.start {
                Some(start) => self.out.push_str(&format!("{}. ", start + i as u64)),
                None => self.out.push_str(if depth % 2 == 1 { "◦ " } else { "▪ " }),
            }
            self.item(item, depth);
        }
    }

    fn inlines(&mut self, inlines: &[Inline]) {
        for inline in inlines {
            self.inline(inline);
        }
    }

    fn inline(&mut self, inline: &Inline) {
        match inline {
            Inline::Text(t) => self.out.push_str(&escape(t)),
            Inline::Code(c) => {
                match self.opts.code {
                    CodeStyle::Pre => self.out.push_str("<code>"),
                    CodeStyle::InlineStyled => self.out.push_str(&format!(
                        "<code style=\"font-family:{MONO_FONT};background:#f4f4f4;padding:0 3px;border-radius:3px\">"
                    )),
                }
                self.out.push_str(&escape(c));
                self.out.push_str("</code>");
            }
            Inline::Strong(c) => self.wrap("strong", c),
            Inline::Emph(c) => self.wrap("em", c),
            Inline::Strike(c) => self.wrap("s", c),
            Inline::Link { url, content, .. } => {
                if is_safe_url(url) {
                    self.out.push_str(&format!("<a href=\"{}\">", escape(url)));
                    self.inlines(content);
                    self.out.push_str("</a>");
                } else {
                    self.inlines(content);
                }
            }
            Inline::Image { url, alt } => {
                // Never emit <img>: the target app would fetch it. Link to it instead.
                let text = if alt.trim().is_empty() {
                    self.labels.image.as_str()
                } else {
                    alt.trim()
                };
                if is_safe_url(url) && !url.is_empty() {
                    self.out
                        .push_str(&format!("<a href=\"{}\">{}</a>", escape(url), escape(text)));
                } else {
                    self.out.push_str(&format!(
                        "[{}: {}]",
                        escape(&self.labels.image),
                        escape(text)
                    ));
                }
            }
            Inline::SoftBreak | Inline::HardBreak => self.out.push_str("<br>"),
        }
    }

    fn wrap(&mut self, tag: &str, content: &[Inline]) {
        self.out.push_str(&format!("<{tag}>"));
        self.inlines(content);
        self.out.push_str(&format!("</{tag}>"));
    }
}

pub(crate) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Leading spaces and runs of spaces become `&nbsp;` so indentation survives apps that
/// collapse whitespace.
fn preserve_spaces(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut prev_space = true;
    for c in line.chars() {
        match c {
            ' ' if prev_space => out.push_str("&nbsp;"),
            '\t' => {
                out.push_str("&nbsp;&nbsp;&nbsp;&nbsp;");
                prev_space = true;
                continue;
            }
            c => out.push(c),
        }
        prev_space = c == ' ';
    }
    out
}

/// Only http(s), mailto and tel, plus scheme-less (relative) URLs.
pub(crate) fn is_safe_url(url: &str) -> bool {
    let url = url.trim();
    let scheme_end = url.find(':');
    let path_start = url.find(['/', '?', '#']);
    match scheme_end {
        Some(i) if path_start.is_none_or(|p| i < p) => {
            let scheme = url[..i].to_ascii_lowercase();
            matches!(scheme.as_str(), "http" | "https" | "mailto" | "tel")
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::parse;

    fn html(md: &str) -> String {
        render(&parse(md), &HtmlOptions::default(), &Labels::default())
    }

    #[test]
    fn escapes_text_and_raw_html() {
        assert_eq!(
            html("a <script>x</script> & b"),
            "<p>a &lt;script&gt;x&lt;/script&gt; &amp; b</p>"
        );
    }

    #[test]
    fn unsafe_links_lose_href() {
        assert_eq!(html("[x](javascript:alert(1))"), "<p>x</p>");
        assert_eq!(html("[x](JavaScript:alert(1))"), "<p>x</p>");
        assert_eq!(
            html("[x](https://a.b/?q=\"1\")"),
            "<p><a href=\"https://a.b/?q=&quot;1&quot;\">x</a></p>"
        );
    }

    #[test]
    fn safe_url_rules() {
        assert!(is_safe_url("https://x"));
        assert!(is_safe_url("mailto:a@b"));
        assert!(is_safe_url("/relative:path"));
        assert!(!is_safe_url("data:text/html,x"));
        assert!(!is_safe_url(" vbscript:x"));
    }

    #[test]
    fn images_become_links() {
        assert_eq!(
            html("![logo](https://x/l.png)"),
            "<p><a href=\"https://x/l.png\">logo</a></p>"
        );
    }

    #[test]
    fn list_items_have_no_paragraphs() {
        assert_eq!(html("- a\n\n- b\n"), "<ul><li>a</li><li>b</li></ul>");
        assert_eq!(
            html("3. a\n4. b"),
            "<ol start=\"3\"><li>a</li><li>b</li></ol>"
        );
    }

    #[test]
    fn flatten_nested_lists() {
        let o = HtmlOptions {
            nested_lists: NestedLists::Flatten,
            ..Default::default()
        };
        let out = render(&parse("- a\n  - b\n    1. c\n- d"), &o, &Labels::default());
        assert_eq!(
            out,
            "<ul><li>a<br>&nbsp;&nbsp;&nbsp;&nbsp;◦ b<br>&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;1. c</li><li>d</li></ul>"
        );
    }

    #[test]
    fn inline_styled_code_preserves_indentation() {
        let o = HtmlOptions {
            code: CodeStyle::InlineStyled,
            ..Default::default()
        };
        let out = render(
            &parse("```\nif x:\n    y  = 1\n```"),
            &o,
            &Labels::default(),
        );
        assert!(
            out.contains("if x:<br>&nbsp;&nbsp;&nbsp;&nbsp;y &nbsp;= 1"),
            "{out}"
        );
    }
}
