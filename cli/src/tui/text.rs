//! Text wrapping by cell width. Counts the wrapped lines, so panels can show the newest ones.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

/// Wrap `line` to `width` cells. Breaks at a space when one fits, else inside the word.
pub fn wrap_line(line: &Line<'static>, width: usize) -> Vec<Line<'static>> {
    if width == 0 || line.width() <= width {
        return vec![line.clone()];
    }
    let cells: Vec<(String, Style, usize)> = line
        .styled_graphemes(Style::default())
        .map(|g| {
            let cell_width = Span::raw(g.symbol).width();
            (g.symbol.to_string(), g.style, cell_width)
        })
        .collect();
    let mut out = Vec::new();
    let mut start = 0;
    while start < cells.len() {
        let (mut end, mut used) = (start, 0);
        while end < cells.len() && used + cells[end].2 <= width {
            used += cells[end].2;
            end += 1;
        }
        // A character wider than the panel still has to move forward.
        end = end.max(start + 1);
        let mut next = end;
        if end < cells.len() {
            // `end` may be the space itself, when the text before it fits exactly.
            let space = (start..=end).rev().find(|&i| cells[i].0 == " ");
            if let Some(i) = space.filter(|&i| cells[start..i].iter().any(|c| c.0 != " ")) {
                (end, next) = (i, i + 1);
            }
        }
        out.push(join(&cells[start..end]));
        start = next;
    }
    out
}

fn join(cells: &[(String, Style, usize)]) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    for (symbol, style, _) in cells {
        match spans.last_mut() {
            Some(last) if last.style == *style => last.content.to_mut().push_str(symbol),
            _ => spans.push(Span::styled(symbol.clone(), *style)),
        }
    }
    Line::from(spans)
}

/// Wrap every line, first to last.
pub fn wrap_all(lines: &[Line<'static>], width: usize) -> Vec<Line<'static>> {
    lines.iter().flat_map(|l| wrap_line(l, width)).collect()
}

/// The last `height` wrapped lines. Wraps only as many of the newest lines as it needs.
pub fn wrap_tail<'a>(
    lines: impl DoubleEndedIterator<Item = &'a String>,
    width: usize,
    height: usize,
) -> Vec<Line<'static>> {
    let mut newest_first = Vec::new();
    for line in lines.rev() {
        if newest_first.len() >= height {
            break;
        }
        newest_first.extend(wrap_line(&Line::raw(line.clone()), width).into_iter().rev());
    }
    newest_first.truncate(height);
    newest_first.reverse();
    newest_first
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Color;

    fn wrap(text: &str, width: usize) -> Vec<String> {
        wrap_line(&Line::raw(text.to_string()), width)
            .iter()
            .map(Line::to_string)
            .collect()
    }

    #[test]
    fn wraps_empty_exact_long_and_wide_text() {
        assert_eq!(wrap("", 5), [""]);
        assert_eq!(wrap("abcde", 5), ["abcde"]);
        assert_eq!(wrap("abcde fg", 5), ["abcde", "fg"]);
        assert_eq!(wrap("ab cd ef", 5), ["ab cd", "ef"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(wrap("  abcdefgh", 5), ["  abc", "defgh"]);
        assert_eq!(wrap("日本語", 5), ["日本", "語"]);
        assert_eq!(wrap("日本", 1), ["日", "本"]);
    }

    #[test]
    fn keeps_the_span_styles() {
        let red = Style::new().fg(Color::Red);
        let line = Line::from(vec![Span::raw("ab "), Span::styled("cdef", red)]);
        let wrapped = wrap_line(&line, 4);
        assert_eq!(wrapped.len(), 2);
        assert_eq!(wrapped[1].spans, [Span::styled("cdef", red)]);
    }

    #[test]
    fn tail_keeps_the_newest_wrapped_lines() {
        let lines: Vec<String> = vec!["old".into(), "aa bb cc".into(), "new".into()];
        let kept: Vec<String> = wrap_tail(lines.iter(), 2, 3)
            .iter()
            .map(Line::to_string)
            .collect();
        assert_eq!(kept, ["cc", "ne", "w"]);
    }
}
