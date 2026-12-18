use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::model::{App, Row};

const KEYS_MAX: usize = 40;
const WHAT_MAX: usize = 52;
/// Columns the raw-action column needs to be worth showing.
const RAW_MIN: usize = 14;

pub fn render(frame: &mut Frame, app: &mut App) {
    let names: Vec<&str> = app.sources.iter().map(|s| s.name()).collect();
    let block = Block::bordered().title(Line::from(vec![
        " cheatsheet ".bold(),
        format!("· {} ", names.join(" · ")).dim(),
    ]));
    let inner = block.inner(frame.area());
    frame.render_widget(block, frame.area());

    let [search, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("› ", Style::new().fg(Color::Cyan).bold()),
            if app.filter.is_empty() {
                "type to filter · !k scopes to a source".dim()
            } else {
                Span::raw(app.filter.clone())
            },
            Span::styled("▏", Style::new().fg(Color::Cyan)),
        ])),
        search,
    );

    let rows = app.rows();
    let height = usize::from(body.height);
    let width = usize::from(body.width);
    let style = app.style;
    let keys_w = column_width(&rows, KEYS_MAX, |e, line| &e.keys_in(style)[line]);
    let what_w = column_width(
        &rows,
        WHAT_MAX,
        |e, line| if line == 0 { &e.what } else { "" },
    );
    let show_raw = width > 2 + keys_w + 2 + what_w + 2 + RAW_MIN;

    let max_scroll = rows.len().saturating_sub(height);
    let scroll = app.scroll.min(max_scroll);
    let lines: Vec<Line> = rows
        .iter()
        .skip(scroll)
        .take(height)
        .map(|row| match row {
            Row::Header(source, group) => Line::from(Span::styled(
                format!("{} · {}", source.name(), group.title()).to_uppercase(),
                Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            )),
            Row::Entry(e, line) => {
                let mut spans = vec![
                    Span::raw("  "),
                    Span::styled(
                        fit(&e.keys_in(style)[*line], keys_w),
                        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    ),
                ];
                // further keys of the same action sit under the first, alone
                if *line > 0 {
                    return Line::from(spans);
                }
                spans.push(Span::raw("  "));
                spans.push(Span::raw(fit(&e.what, what_w)));
                if show_raw {
                    spans.push(Span::raw("  "));
                    spans.push(Span::styled(
                        fit(&e.raw, width - (2 + keys_w + 2 + what_w + 2)),
                        Style::new().add_modifier(Modifier::DIM),
                    ));
                }
                Line::from(spans)
            }
        })
        .collect();

    if lines.is_empty() {
        frame.render_widget(Paragraph::new("  no binding matches".dim()), body);
    } else {
        frame.render_widget(Paragraph::new(lines), body);
    }

    let entries = rows
        .iter()
        .filter(|r| matches!(r, Row::Entry(_, 0)))
        .count();
    let total = app.entries.len();
    let count = if entries == total {
        format!("{total} bindings")
    } else {
        format!("{entries} of {total}")
    };
    let mut footer_line = vec![Span::styled(
        format!(
            "{count} · ↑↓ PgUp PgDn scroll · Tab keys: {} · Esc clear, then quit",
            app.style.label()
        ),
        Style::new().add_modifier(Modifier::DIM),
    )];
    if !app.warnings.is_empty() {
        footer_line.push(Span::styled(
            format!(" · ⚠ {}", app.warnings.join("; ")),
            Style::new().fg(Color::Yellow),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(footer_line)), footer);

    app.viewport = height;
    app.scroll = scroll;
}

fn column_width(
    rows: &[Row],
    cap: usize,
    field: impl Fn(&crate::model::Entry, usize) -> &str,
) -> usize {
    rows.iter()
        .filter_map(|r| match r {
            Row::Entry(e, line) => Some(field(e, *line).chars().count()),
            Row::Header(..) => None,
        })
        .max()
        .unwrap_or(0)
        .min(cap)
}

/// Pad or cut `text` to exactly `width` columns, marking a cut with `…`.
fn fit(text: &str, width: usize) -> String {
    let len = text.chars().count();
    if len <= width {
        format!("{text:width$}")
    } else {
        let kept: String = text.chars().take(width.saturating_sub(1)).collect();
        format!("{kept}…")
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::model::{
        KeyStyle, entries, kitty_entries, parse_reply,
        tests::{KITTY_SAMPLE, SAMPLE},
    };

    fn screen(app: &mut App, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| render(f, app)).unwrap();
        let buf = terminal.backend().buffer().clone();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buf[(x, y)].symbol().to_owned())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    fn app() -> App {
        let mut all = entries(&parse_reply(SAMPLE).unwrap());
        all.extend(kitty_entries(KITTY_SAMPLE).unwrap());
        App::new(all, Vec::new(), String::new(), KeyStyle::Glyphs)
    }

    #[test]
    fn shows_sections_keys_wording_and_raw_actions() {
        let lines = screen(&mut app(), 100, 30).join("\n");
        for needle in [
            "cheatsheet",
            "driftwm · kitty",
            "DRIFTWM · APPS",
            "KITTY · CLIPBOARD",
            "⌘ ⏎",
            "Open a terminal",
            "exec-terminal",
            "DRIFTWM · MODIFIER TAPS",
            "⌥ ⇧ tap",
            "14 bindings",
        ] {
            assert!(lines.contains(needle), "missing {needle:?} in:\n{lines}");
        }
    }

    #[test]
    fn filter_narrows_the_list_and_the_count() {
        let mut app = app();
        app.edit_filter(|f| f.push_str("zoom"));
        let lines = screen(&mut app, 100, 30).join("\n");
        assert!(lines.contains("2 of 14"), "{lines}");
        assert!(lines.contains("Zoom in"));
        assert!(!lines.contains("Open a terminal"));
    }

    #[test]
    fn empty_result_says_so() {
        let mut app = app();
        app.edit_filter(|f| f.push_str("xyzzy"));
        assert!(
            screen(&mut app, 100, 20)
                .join("\n")
                .contains("no binding matches")
        );
    }

    #[test]
    fn scroll_is_clamped_to_the_last_page() {
        let mut app = app();
        app.scroll_by(10_000);
        let lines = screen(&mut app, 100, 12);
        assert!(app.scroll > 0 && app.scroll < 10_000);
        assert!(lines.join("\n").contains("future_action"), "{lines:?}");
    }

    #[test]
    fn narrow_terminals_drop_the_raw_column_instead_of_overflowing() {
        let mut app = app();
        app.edit_filter(|f| f.push_str("!d"));
        let lines = screen(&mut app, 52, 20).join("\n");
        assert!(lines.contains("Open a terminal"));
        assert!(!lines.contains("exec-terminal"));
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis() {
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("ab", 4), "ab  ");
    }

    #[test]
    fn extra_keys_of_an_action_sit_under_the_first_with_no_wording() {
        let mut app = app();
        app.edit_filter(|f| f.push_str("bigger"));
        let lines = screen(&mut app, 100, 12);
        let first = lines
            .iter()
            .position(|l| l.contains("Bigger font"))
            .unwrap();
        assert!(lines[first].contains("⌃ ⇧ +"), "{lines:?}");
        assert!(lines[first + 1].contains("⌃ ⇧ ="), "{lines:?}");
        assert!(!lines[first + 1].contains("Bigger"), "{lines:?}");
    }

    #[test]
    fn names_style_spells_the_keys_out() {
        let mut app = app();
        app.style = KeyStyle::Names;
        let lines = screen(&mut app, 100, 30).join("\n");
        assert!(lines.contains("Super + Return"), "{lines}");
        assert!(lines.contains("Ctrl + Shift + C"), "{lines}");
        assert!(!lines.contains("⌘"), "{lines}");
    }
}
