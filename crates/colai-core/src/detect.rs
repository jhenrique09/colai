//! Decides whether clipboard text "is markdown" worth converting.
//!
//! The score comes from structural events reported by the parser (never from regexes over
//! the raw text), so things like `2 * 3 * 4` or `snake_case_names` don't count. Each kind
//! of signal has a weight and a cap, so a single repeated construct can't dominate. Text
//! that looks like source code is penalised, because pasting code with `# comments` into
//! a chat must not turn the comments into headings.

use pulldown_cmark::{CodeBlockKind, Event, LinkType, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};

use crate::ast::options;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sensitivity {
    Low,
    #[default]
    Medium,
    High,
}

impl Sensitivity {
    /// Minimum score needed to convert.
    pub fn threshold(self) -> f32 {
        match self {
            Sensitivity::High => 2.0,
            Sensitivity::Medium => 3.0,
            Sensitivity::Low => 5.0,
        }
    }
}

/// Counts of the structural signals found in the text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Signals {
    pub atx_headings: u32,
    pub setext_headings: u32,
    pub strong: u32,
    pub emphasis: u32,
    pub strikethrough: u32,
    pub inline_code: u32,
    pub fenced_code: u32,
    pub indented_code: u32,
    pub tables: u32,
    pub inline_links: u32,
    pub autolinks: u32,
    pub lists_multi: u32,
    pub task_items: u32,
    pub quotes: u32,
    pub rules: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// Final score, after the code penalty and the length factor.
    pub value: f32,
    /// Sum of the capped signal weights, before adjustments.
    pub raw: f32,
    /// Fraction (0..=1) of non-empty lines outside fenced code that look like source code.
    pub code_ratio: f32,
    pub signals: Signals,
}

impl Score {
    pub fn is_markdown(&self, sensitivity: Sensitivity) -> bool {
        self.value >= sensitivity.threshold()
    }
}

fn capped(count: u32, weight: f32, cap: f32) -> f32 {
    (count as f32 * weight).min(cap)
}

impl Signals {
    fn weighted(&self) -> f32 {
        capped(self.atx_headings, 2.5, 7.5)
            + capped(self.setext_headings, 1.0, 2.0)
            + capped(self.strong, 3.0, 6.0)
            + capped(self.emphasis, 1.0, 3.0)
            + capped(self.strikethrough, 1.0, 2.0)
            + capped(self.inline_code, 1.0, 3.0)
            + capped(self.fenced_code, 3.0, 6.0)
            + capped(self.indented_code, 0.5, 1.0)
            + capped(self.tables, 4.0, 8.0)
            + capped(self.inline_links, 3.0, 6.0)
            + capped(self.autolinks, 0.5, 1.0)
            + capped(self.lists_multi, 1.5, 4.5)
            + capped(self.task_items, 1.0, 2.0)
            + capped(self.quotes, 1.0, 2.0)
            + capped(self.rules, 0.5, 1.0)
    }
}

pub fn detect(text: &str) -> Score {
    let mut s = Signals::default();
    // Item counts of the lists currently open (innermost last).
    let mut lists: Vec<u32> = Vec::new();
    // Byte ranges of fenced code blocks, excluded from the code-likeness check.
    let mut fenced: Vec<std::ops::Range<usize>> = Vec::new();

    for (event, range) in Parser::new_ext(text, options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { .. }) => {
                if text[range].trim_start().starts_with('#') {
                    s.atx_headings += 1;
                } else {
                    s.setext_headings += 1;
                }
            }
            Event::Start(Tag::Strong) => s.strong += 1,
            Event::Start(Tag::Emphasis) => s.emphasis += 1,
            Event::Start(Tag::Strikethrough) => s.strikethrough += 1,
            Event::Code(_) => s.inline_code += 1,
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))) => {
                s.fenced_code += 1;
                fenced.push(range);
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)) => s.indented_code += 1,
            Event::Start(Tag::Table(_)) => s.tables += 1,
            Event::Start(Tag::Link { link_type, .. }) => match link_type {
                LinkType::Autolink | LinkType::Email => s.autolinks += 1,
                _ => s.inline_links += 1,
            },
            Event::Start(Tag::Image { .. }) => s.inline_links += 1,
            Event::Start(Tag::List(_)) => lists.push(0),
            Event::Start(Tag::Item) => {
                if let Some(n) = lists.last_mut() {
                    *n += 1;
                }
            }
            Event::End(TagEnd::List(_)) => {
                if lists.pop().unwrap_or(0) >= 2 {
                    s.lists_multi += 1;
                }
            }
            Event::TaskListMarker(_) => s.task_items += 1,
            Event::Start(Tag::BlockQuote(_)) => s.quotes += 1,
            Event::Rule => s.rules += 1,
            _ => {}
        }
    }

    let raw = s.weighted();
    let code_ratio = code_ratio(text, &fenced);
    let code_factor = (1.0 - 2.0 * code_ratio).max(0.0);
    // Long texts need proportionally more evidence (from 1x at 500 chars up to 2x at
    // 4000+), so a stray `**` in a long plain email doesn't flip it.
    let chars = text.chars().count() as f32;
    let length_factor = 1.0 + ((chars - 500.0).max(0.0) / 3500.0).min(1.0);
    Score {
        value: raw * code_factor / length_factor,
        raw,
        code_ratio,
        signals: s,
    }
}

/// Line prefixes that are very unlikely to start a line of prose (in pt or en). Words
/// that are common at the start of chat lines ("let me", "use o", "pub", "@fulano") are
/// deliberately left out.
const CODE_PREFIXES: &[&str] = &[
    "def ",
    "class ",
    "fn ",
    "const ",
    "var ",
    "function ",
    "if (",
    "for (",
    "while (",
    "#include",
    "#define",
    "#!/",
    "public ",
    "private ",
    "async fn",
    "impl ",
    "struct ",
    "SELECT ",
    "INSERT ",
    "UPDATE ",
    "DELETE ",
    "//",
    "/*",
    "*/",
    "$ ",
];

fn is_identifier_path(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '[' | ']' | '$' | ':'))
}

fn looks_like_code(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    if CODE_PREFIXES.iter().any(|p| t.starts_with(p)) {
        return true;
    }
    // `import x` / `from x import y` (Python, JS), but not "import the file".
    if (t.starts_with("import ")
        && (t.contains(" from ") || t.contains(" as ") || t.split_whitespace().count() == 2))
        || (t.starts_with("from ") && t.contains(" import "))
    {
        return true;
    }
    if t.ends_with(';') || t.ends_with('{') || matches!(t, "}" | "};" | ")" | "})" | "]") {
        return true;
    }
    if t.contains(" => ") || t.contains("();") || t.contains("->") && t.ends_with(':') {
        return true;
    }
    // Assignments like `x = 1` / `foo.bar = baz`.
    if let Some((lhs, _)) = t.split_once(" = ") {
        if is_identifier_path(lhs.trim()) {
            return true;
        }
    }
    // Calls like `print(df.head())` / `console.log(x)`.
    if t.ends_with(')') {
        if let Some((callee, _)) = t.split_once('(') {
            return is_identifier_path(callee);
        }
    }
    false
}

fn code_ratio(text: &str, fenced: &[std::ops::Range<usize>]) -> f32 {
    let mut total = 0u32;
    let mut code = 0u32;
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        if fenced.iter().any(|r| r.contains(&start)) || line.trim().is_empty() {
            continue;
        }
        total += 1;
        if looks_like_code(line) {
            code += 1;
        }
    }
    if total == 0 {
        0.0
    } else {
        code as f32 / total as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_bold_converts_at_medium() {
        assert!(detect("**Atenção:** reunião às 15h").is_markdown(Sensitivity::Medium));
    }

    #[test]
    fn plain_text_does_not_convert() {
        let s = detect("Oi, tudo bem? Amanhã a gente se fala.\nAbraço");
        assert_eq!(s.raw, 0.0);
        assert!(!s.is_markdown(Sensitivity::High));
    }

    #[test]
    fn arithmetic_and_snake_case_are_not_emphasis() {
        let s = detect("o total é 2 * 3 * 4 e a variável é my_var_name");
        assert_eq!(s.signals.emphasis, 0);
        assert_eq!(s.signals.strong, 0);
    }

    #[test]
    fn python_with_comments_is_not_markdown() {
        let code = "# carrega os dados\nimport pandas as pd\ndf = pd.read_csv('x.csv')\n# filtra\ndf = df[df.a > 1]\nprint(df.head())\n";
        let s = detect(code);
        assert_eq!(s.signals.atx_headings, 2);
        assert!(s.code_ratio >= 0.5, "{s:?}");
        assert!(!s.is_markdown(Sensitivity::High), "{s:?}");
    }

    #[test]
    fn fenced_code_does_not_count_as_code_lines() {
        let md = "## Exemplo\n\n```js\nconst a = 1;\nfunction f() {\n  return a;\n}\n```\n";
        let s = detect(md);
        assert_eq!(s.code_ratio, 0.0);
        assert!(s.is_markdown(Sensitivity::Low), "{s:?}");
    }

    #[test]
    fn sensitivity_order() {
        assert!(Sensitivity::High.threshold() < Sensitivity::Medium.threshold());
        assert!(Sensitivity::Medium.threshold() < Sensitivity::Low.threshold());
    }
}
