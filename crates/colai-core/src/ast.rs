//! Small owned AST built from `pulldown-cmark` events.
//!
//! The renderers work on this tree instead of the raw event stream because several
//! constructs (tables, nested lists, emphasis at word boundaries) need to look at whole
//! subtrees before deciding what to emit.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, LinkType, Options, Parser, Tag};
use std::iter::Peekable;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading { level: u8, content: Vec<Inline> },
    Paragraph(Vec<Inline>),
    List(List),
    CodeBlock { lang: Option<String>, code: String },
    Quote(Vec<Block>),
    Table(Table),
    Rule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    /// `Some(start)` for ordered lists.
    pub start: Option<u64>,
    pub items: Vec<ListItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    /// `Some(checked)` for GFM task list items.
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub alignments: Vec<Align>,
    pub header: Vec<Vec<Inline>>,
    pub rows: Vec<Vec<Vec<Inline>>>,
}

impl Table {
    pub fn columns(&self) -> usize {
        self.rows
            .iter()
            .map(Vec::len)
            .chain([self.header.len(), self.alignments.len()])
            .max()
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Code(String),
    Strong(Vec<Inline>),
    Emph(Vec<Inline>),
    Strike(Vec<Inline>),
    Link {
        url: String,
        content: Vec<Inline>,
        kind: LinkKind,
    },
    Image {
        url: String,
        alt: String,
    },
    SoftBreak,
    HardBreak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// `[text](url)` and reference links.
    Inline,
    /// `<https://...>` / `<user@host>`.
    Autolink,
}

pub(crate) fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
}

/// Parses markdown (CommonMark + GFM tables, strikethrough and task lists).
///
/// Raw HTML in the input is kept as literal text: the output must be safe to paste in chat.
pub fn parse(text: &str) -> Document {
    let mut b = Builder {
        events: Parser::new_ext(text, options()).peekable(),
        tasks: Vec::new(),
    };
    Document { blocks: b.blocks() }
}

struct Builder<'a> {
    events: Peekable<Parser<'a>>,
    /// One slot per list item being built (innermost last). The task marker is reported
    /// right after `Start(Item)` in tight lists but inside the first paragraph in loose
    /// ones, so it is captured wherever it shows up and attached to the innermost item.
    tasks: Vec<Option<bool>>,
}

fn is_inline_event(e: &Event<'_>) -> bool {
    match e {
        Event::Text(_)
        | Event::Code(_)
        | Event::InlineHtml(_)
        | Event::Html(_)
        | Event::SoftBreak
        | Event::HardBreak
        | Event::FootnoteReference(_)
        | Event::InlineMath(_)
        | Event::DisplayMath(_) => true,
        Event::Start(tag) => matches!(
            tag,
            Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Link { .. }
                | Tag::Image { .. }
                | Tag::Superscript
                | Tag::Subscript
        ),
        _ => false,
    }
}

impl Builder<'_> {
    /// Consumes block-level events until the end tag of the enclosing container
    /// (or the end of input).
    fn blocks(&mut self) -> Vec<Block> {
        let mut out = Vec::new();
        loop {
            if self.events.peek().is_some_and(is_inline_event) {
                let content = self.inline_run();
                if !content.is_empty() {
                    out.push(Block::Paragraph(content));
                }
                continue;
            }
            let Some(event) = self.events.next() else {
                break;
            };
            match event {
                Event::End(_) => break,
                Event::Rule => out.push(Block::Rule),
                Event::Start(tag) => self.block(tag, &mut out),
                Event::TaskListMarker(checked) => {
                    if let Some(slot) = self.tasks.last_mut() {
                        *slot = Some(checked);
                    }
                }
                _ => {}
            }
        }
        out
    }

    fn block(&mut self, tag: Tag<'_>, out: &mut Vec<Block>) {
        match tag {
            Tag::Paragraph => {
                let content = self.inlines();
                if !content.is_empty() {
                    out.push(Block::Paragraph(content));
                }
            }
            Tag::Heading { level, .. } => {
                let content = self.inlines();
                out.push(Block::Heading {
                    level: level as u8,
                    content,
                });
            }
            Tag::BlockQuote(_) => out.push(Block::Quote(self.blocks())),
            Tag::CodeBlock(kind) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .map(str::to_owned)
                        .filter(|s| !s.is_empty()),
                    CodeBlockKind::Indented => None,
                };
                let mut code = self.raw_text();
                if code.ends_with('\n') {
                    code.pop();
                }
                out.push(Block::CodeBlock { lang, code });
            }
            Tag::HtmlBlock => {
                let raw = self.raw_text();
                let raw = raw.trim_end_matches('\n');
                if !raw.is_empty() {
                    let mut content = Vec::new();
                    for (i, line) in raw.split('\n').enumerate() {
                        if i > 0 {
                            content.push(Inline::SoftBreak);
                        }
                        content.push(Inline::Text(line.to_owned()));
                    }
                    out.push(Block::Paragraph(content));
                }
            }
            Tag::List(start) => out.push(Block::List(self.list(start))),
            Tag::Table(alignments) => out.push(Block::Table(self.table(alignments))),
            // Footnotes, definition lists, metadata etc. are not enabled; if anything
            // else shows up, keep its children.
            _ => out.extend(self.blocks()),
        }
    }

    fn list(&mut self, start: Option<u64>) -> List {
        let mut items = Vec::new();
        while let Some(event) = self.events.next() {
            match event {
                Event::Start(Tag::Item) => {
                    self.tasks.push(None);
                    let blocks = self.blocks();
                    let task = self.tasks.pop().flatten();
                    items.push(ListItem { task, blocks });
                }
                Event::End(_) => break,
                _ => {}
            }
        }
        List { start, items }
    }

    fn table(&mut self, alignments: Vec<Alignment>) -> Table {
        let alignments = alignments
            .into_iter()
            .map(|a| match a {
                Alignment::None => Align::None,
                Alignment::Left => Align::Left,
                Alignment::Center => Align::Center,
                Alignment::Right => Align::Right,
            })
            .collect();
        let mut header = Vec::new();
        let mut rows = Vec::new();
        while let Some(event) = self.events.next() {
            match event {
                Event::Start(Tag::TableHead) => header = self.cells(),
                Event::Start(Tag::TableRow) => rows.push(self.cells()),
                Event::End(_) => break,
                _ => {}
            }
        }
        Table {
            alignments,
            header,
            rows,
        }
    }

    fn cells(&mut self) -> Vec<Vec<Inline>> {
        let mut cells = Vec::new();
        while let Some(event) = self.events.next() {
            match event {
                Event::Start(Tag::TableCell) => cells.push(self.inlines()),
                Event::End(_) => break,
                _ => {}
            }
        }
        cells
    }

    /// Concatenates text until the end of the current container (code and HTML blocks).
    fn raw_text(&mut self) -> String {
        let mut s = String::new();
        for event in self.events.by_ref() {
            match event {
                Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => s.push_str(&t),
                Event::End(_) => break,
                _ => {}
            }
        }
        s
    }

    /// Inline content that appears directly inside a container (tight list items).
    fn inline_run(&mut self) -> Vec<Inline> {
        let mut out = Vec::new();
        while self.events.peek().is_some_and(is_inline_event) {
            let event = self.events.next().expect("peeked");
            self.inline(event, &mut out);
        }
        trim_breaks(&mut out);
        out
    }

    /// Consumes inline events until the end tag of the enclosing inline container.
    fn inlines(&mut self) -> Vec<Inline> {
        let mut out = Vec::new();
        while let Some(event) = self.events.next() {
            if let Event::End(_) = event {
                break;
            }
            self.inline(event, &mut out);
        }
        trim_breaks(&mut out);
        out
    }

    fn inline(&mut self, event: Event<'_>, out: &mut Vec<Inline>) {
        match event {
            Event::Text(t) | Event::InlineHtml(t) | Event::Html(t) => push_text(out, &t),
            Event::Code(c) => out.push(Inline::Code(c.into_string())),
            Event::InlineMath(m) | Event::DisplayMath(m) => out.push(Inline::Code(m.into_string())),
            Event::SoftBreak => out.push(Inline::SoftBreak),
            Event::HardBreak => out.push(Inline::HardBreak),
            Event::FootnoteReference(label) => push_text(out, &format!("[^{label}]")),
            Event::TaskListMarker(checked) => {
                if let Some(slot) = self.tasks.last_mut() {
                    *slot = Some(checked);
                }
            }
            Event::Start(tag) => match tag {
                Tag::Strong => wrap(out, Inline::Strong, self.inlines()),
                Tag::Emphasis => wrap(out, Inline::Emph, self.inlines()),
                Tag::Strikethrough => wrap(out, Inline::Strike, self.inlines()),
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                } => {
                    let kind = match link_type {
                        LinkType::Autolink | LinkType::Email => LinkKind::Autolink,
                        _ => LinkKind::Inline,
                    };
                    let mut url = dest_url.into_string();
                    if link_type == LinkType::Email && !url.starts_with("mailto:") {
                        url.insert_str(0, "mailto:");
                    }
                    let content = self.inlines();
                    out.push(Inline::Link { url, content, kind });
                }
                Tag::Image { dest_url, .. } => {
                    let alt = plain_text(&self.inlines());
                    out.push(Inline::Image {
                        url: dest_url.into_string(),
                        alt,
                    });
                }
                _ => {
                    for inline in self.inlines() {
                        match inline {
                            Inline::Text(t) => push_text(out, &t),
                            other => out.push(other),
                        }
                    }
                }
            },
            Event::End(_) | Event::Rule => {}
        }
    }
}

fn wrap(out: &mut Vec<Inline>, f: fn(Vec<Inline>) -> Inline, content: Vec<Inline>) {
    if !content.is_empty() {
        out.push(f(content));
    }
}

fn push_text(out: &mut Vec<Inline>, t: &str) {
    if t.is_empty() {
        return;
    }
    if let Some(Inline::Text(prev)) = out.last_mut() {
        prev.push_str(t);
    } else {
        out.push(Inline::Text(t.to_owned()));
    }
}

fn trim_breaks(out: &mut Vec<Inline>) {
    while matches!(out.last(), Some(Inline::SoftBreak | Inline::HardBreak)) {
        out.pop();
    }
    while matches!(out.first(), Some(Inline::SoftBreak | Inline::HardBreak)) {
        out.remove(0);
    }
}

/// Text content of inlines, without any markup. Breaks become a single space.
pub fn plain_text(inlines: &[Inline]) -> String {
    let mut s = String::new();
    collect_plain(inlines, &mut s);
    s
}

fn collect_plain(inlines: &[Inline], s: &mut String) {
    for inline in inlines {
        match inline {
            Inline::Text(t) | Inline::Code(t) => s.push_str(t),
            Inline::Strong(c) | Inline::Emph(c) | Inline::Strike(c) => collect_plain(c, s),
            Inline::Link { content, .. } => collect_plain(content, s),
            Inline::Image { alt, .. } => s.push_str(alt),
            Inline::SoftBreak | Inline::HardBreak => s.push(' '),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Inline {
        Inline::Text(s.into())
    }

    #[test]
    fn tight_list_items_become_paragraphs() {
        let doc = parse("- a\n- **b**\n  - c\n");
        let Block::List(list) = &doc.blocks[0] else {
            panic!("{doc:?}")
        };
        assert_eq!(list.start, None);
        assert_eq!(list.items.len(), 2);
        assert_eq!(
            list.items[0].blocks,
            vec![Block::Paragraph(vec![text("a")])]
        );
        assert_eq!(list.items[1].blocks.len(), 2);
        assert!(matches!(list.items[1].blocks[1], Block::List(_)));
    }

    #[test]
    fn task_items() {
        let doc = parse("- [x] done\n- [ ] todo\n");
        let Block::List(list) = &doc.blocks[0] else {
            panic!()
        };
        assert_eq!(list.items[0].task, Some(true));
        assert_eq!(list.items[1].task, Some(false));
        assert_eq!(
            list.items[1].blocks,
            vec![Block::Paragraph(vec![text("todo")])]
        );
    }

    #[test]
    fn task_items_in_loose_and_nested_lists() {
        // Loose list: the marker comes inside the paragraph.
        let doc = parse("- a\n\n- [x] feito\n- [ ] pendente\n");
        let Block::List(list) = &doc.blocks[0] else {
            panic!()
        };
        let tasks: Vec<_> = list.items.iter().map(|i| i.task).collect();
        assert_eq!(tasks, vec![None, Some(true), Some(false)]);
        assert_eq!(
            list.items[1].blocks,
            vec![Block::Paragraph(vec![text("feito")])]
        );

        // The outer marker must not leak into (or be stolen by) the nested item.
        let doc = parse("- [x] pai\n  - filho\n  - [ ] neto\n");
        let Block::List(list) = &doc.blocks[0] else {
            panic!()
        };
        assert_eq!(list.items[0].task, Some(true));
        let Block::List(nested) = &list.items[0].blocks[1] else {
            panic!()
        };
        assert_eq!(nested.items[0].task, None);
        assert_eq!(nested.items[1].task, Some(false));
    }

    #[test]
    fn raw_html_is_literal_text() {
        let doc = parse("a <b>x</b>\n\n<div>\nhi\n</div>\n");
        assert_eq!(doc.blocks[0], Block::Paragraph(vec![text("a <b>x</b>")]));
        assert_eq!(
            doc.blocks[1],
            Block::Paragraph(vec![
                text("<div>"),
                Inline::SoftBreak,
                text("hi"),
                Inline::SoftBreak,
                text("</div>")
            ])
        );
    }

    #[test]
    fn table_and_code() {
        let doc = parse("| a | b |\n|:-|-:|\n| 1 | 2 |\n\n```rust title\nfn x() {}\n```\n");
        let Block::Table(t) = &doc.blocks[0] else {
            panic!()
        };
        assert_eq!(t.alignments, vec![Align::Left, Align::Right]);
        assert_eq!(t.rows.len(), 1);
        assert_eq!(
            doc.blocks[1],
            Block::CodeBlock {
                lang: Some("rust".into()),
                code: "fn x() {}".into()
            }
        );
    }

    #[test]
    fn email_autolink_gets_mailto() {
        let doc = parse("<a@example.com>");
        let Block::Paragraph(p) = &doc.blocks[0] else {
            panic!()
        };
        assert!(
            matches!(&p[0], Inline::Link { url, kind: LinkKind::Autolink, .. } if url == "mailto:a@example.com")
        );
    }
}
