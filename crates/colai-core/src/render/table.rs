//! Tables as aligned monospace text.

use unicode_width::UnicodeWidthStr;

use crate::ast::{Align, Table, plain_text};

/// Lays the table out as aligned columns:
///
/// ```text
/// Nome | Idade
/// -----+------
/// Ana  |    30
/// ```
///
/// Cell formatting is dropped (it can't be shown inside monospace). Widths use
/// `unicode-width`, so accents, CJK and emoji line up in a monospace font.
pub fn monospace(table: &Table) -> String {
    let cols = table.columns();
    if cols == 0 {
        return String::new();
    }
    let row_text = |row: &[Vec<crate::ast::Inline>]| -> Vec<String> {
        (0..cols)
            .map(|i| {
                row.get(i)
                    .map(|c| plain_text(c).trim().to_owned())
                    .unwrap_or_default()
            })
            .collect()
    };
    let header = row_text(&table.header);
    let rows: Vec<Vec<String>> = table.rows.iter().map(|r| row_text(r)).collect();

    let mut widths = vec![1usize; cols];
    for row in std::iter::once(&header).chain(&rows) {
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(cell.width());
        }
    }
    let align = |i: usize| table.alignments.get(i).copied().unwrap_or(Align::None);

    let line = |row: &[String]| -> String {
        let cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(i, cell)| pad(cell, widths[i], align(i)))
            .collect();
        cells.join(" | ").trim_end().to_owned()
    };

    let mut out = Vec::with_capacity(rows.len() + 2);
    out.push(line(&header));
    out.push(
        widths
            .iter()
            .map(|w| "-".repeat(*w))
            .collect::<Vec<_>>()
            .join("-+-"),
    );
    out.extend(rows.iter().map(|r| line(r)));
    out.join("\n")
}

fn pad(cell: &str, width: usize, align: Align) -> String {
    let gap = width.saturating_sub(cell.width());
    let (left, right) = match align {
        Align::Right => (gap, 0),
        Align::Center => (gap / 2, gap - gap / 2),
        Align::Left | Align::None => (0, gap),
    };
    format!("{}{}{}", " ".repeat(left), cell, " ".repeat(right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{Block, parse};

    fn table(md: &str) -> Table {
        match parse(md).blocks.into_iter().next() {
            Some(Block::Table(t)) => t,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn aligns_columns_by_display_width() {
        let t = table("| Nome | Idade |\n|---|--:|\n| João | 30 |\n| 李小龍 | 7 |\n");
        assert_eq!(
            monospace(&t),
            "Nome   | Idade\n-------+------\nJoão   |    30\n李小龍 |     7"
        );
    }

    #[test]
    fn missing_cells_are_blank() {
        let t = table("| a | b | c |\n|---|---|---|\n| 1 |\n");
        assert_eq!(monospace(&t), "a | b | c\n--+---+--\n1 |   |");
    }
}
