use crate::app::{App, Tab};
use fiches_i18n::{LanguageChoice, tr};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

pub(super) fn draw_help_overlay(app: &App, frame: &mut Frame) {
    let theme = app.theme();
    let area = centered_rect(64, 70, frame.area());
    frame.render_widget(Clear, area);

    let key_style = Style::default()
        .fg(theme.accent)
        .add_modifier(Modifier::BOLD);
    let heading_style = Style::default()
        .fg(theme.field)
        .add_modifier(Modifier::BOLD);

    let row = |key: &str, desc: String| {
        Line::from(vec![
            Span::styled(format!("  {key:<12}"), key_style),
            Span::raw(desc),
        ])
    };

    let mut lines = vec![
        Line::from(Span::styled(tr!("help-global-heading"), heading_style)),
        row("Tab / S-Tab", tr!("help-tabs")),
        row("j / k / ↑ / ↓", tr!("help-nav")),
        row("/", tr!("help-search")),
        row("a", tr!("help-acquire")),
        row(",", tr!("help-prefs")),
        row("?", tr!("help-help")),
        row("q", tr!("help-quit")),
        Line::from(""),
        Line::from(Span::styled(tr!("help-tab-heading"), heading_style)),
    ];

    if app.merge_view.is_some() {
        lines.push(row("← / g", tr!("sync-label-library")));
        lines.push(row("→ / p", tr!("sync-label-project")));
        lines.push(row("Enter", tr!("sync-action-merge-fields")));
        lines.push(row("Esc", tr!("help-back")));
    } else if app.tab == Tab::Projects && app.sync_view.is_some() {
        lines.push(row("g", tr!("help-sync-global")));
        lines.push(row("p", tr!("help-sync-project")));
        lines.push(row("i", tr!("help-sync-ignore")));
        lines.push(row("m", tr!("help-sync-merge")));
        lines.push(row("a", tr!("help-sync-apply")));
        lines.push(row("Esc", tr!("help-back")));
    } else if app.tab == Tab::Projects {
        lines.push(row("s / Enter", tr!("help-sync-open")));
    } else if app.tab == Tab::Acquire {
        lines.push(row("i / / / a", tr!("help-acquire-edit")));
        lines.push(row("Enter", tr!("help-acquire-add")));
    } else if app.tab == Tab::Library {
        lines.push(row("o", tr!("help-open-pdf")));
        lines.push(row("n", tr!("help-open-note")));
        lines.push(row("Esc", tr!("help-back")));
    } else {
        lines.push(row("Esc", tr!("help-back")));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent))
        .title(tr!("help-title"));
    let widget = Paragraph::new(lines)
        .block(block)
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, area);
}

pub(super) fn draw_preferences_overlay(app: &App, frame: &mut Frame) {
    let theme = app.theme();
    let area = centered_rect(50, 32, frame.area());
    frame.render_widget(Clear, area);

    let lang_label = match app.language_choice {
        LanguageChoice::Auto => tr!("prefs-lang-auto"),
        LanguageChoice::English => tr!("prefs-lang-en"),
        LanguageChoice::French => tr!("prefs-lang-fr"),
    };

    let rows = [
        (tr!("prefs-theme"), app.theme_id.label().to_string()),
        (tr!("prefs-language"), lang_label),
    ];

    let mut lines = vec![Line::from("")];
    for (idx, (label, value)) in rows.iter().enumerate() {
        let selected = idx == app.prefs_selected;
        let bg = if selected {
            Style::default()
                .bg(theme.selection_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        let prefix = if selected { "> " } else { "  " };
        lines.push(Line::from(vec![
            Span::styled(prefix, bg.fg(theme.accent)),
            Span::styled(format!("{label:<14}"), bg.fg(theme.field)),
            Span::styled(format!("‹ {value} ›"), bg),
        ]));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.accent))
        .title(tr!("prefs-title"));
    let widget = Paragraph::new(lines)
        .block(block)
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, area);
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
