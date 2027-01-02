use super::format::{
    duplicate_strength_color, duplicate_strength_label, entry_display_label, format_reasons,
    labeled_colored,
};
use super::render_empty_pair;
use crate::app::{AcquireNotice, App};
use crate::theme::Theme;
use fiches_i18n::tr;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};

pub(super) fn draw_acquire(app: &App, frame: &mut Frame, area: Rect) {
    let theme = app.theme();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    let border_style = if app.acquire_editing {
        Style::default().fg(theme.accent)
    } else {
        Style::default()
    };
    let input_line = if app.acquire_editing {
        query_with_cursor(&app.acquire_query, app.acquire_cursor)
    } else {
        Line::from(app.acquire_query.clone())
    };
    let input = Paragraph::new(input_line).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(border_style)
            .title(tr!("label-query")),
    );
    frame.render_widget(input, rows[0]);

    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(rows[1]);

    if app.acquire_notice == AcquireNotice::Loading {
        let loading = Paragraph::new(tr!("acquire-loading"))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(tr!("tab-acquire")),
            )
            .wrap(Wrap { trim: true });
        frame.render_widget(loading, panes[0]);
        frame.render_widget(
            Paragraph::new("").block(Block::default().borders(Borders::ALL)),
            panes[1],
        );
        return;
    }

    if app.acquire_results.is_empty() {
        let message = match &app.acquire_notice {
            AcquireNotice::Error(err) => err.clone(),
            AcquireNotice::Added => tr!("acquire-added"),
            _ if !app.acquire_query.trim().is_empty() => tr!("acquire-empty"),
            _ => tr!("acquire-idle"),
        };
        render_empty_pair(frame, panes[0], panes[1], tr!("tab-acquire"), message);
        return;
    }

    let items: Vec<ListItem> = app
        .acquire_results
        .iter()
        .map(|candidate| {
            let untitled = tr!("label-untitled");
            let title = candidate.metadata.title.as_deref().unwrap_or(&untitled);
            let year = candidate
                .metadata
                .date
                .map(|d| format!(" ({})", d.year))
                .unwrap_or_default();
            let pcolor = provider_color(&candidate.provider_label, theme);
            let mut spans = vec![
                Span::styled(
                    format!("[{}] ", candidate.provider_label),
                    Style::default().fg(pcolor).add_modifier(Modifier::BOLD),
                ),
                Span::raw(title.to_string()),
            ];
            if !year.is_empty() {
                spans.push(Span::styled(year, Style::default().fg(theme.base)));
            }
            if !candidate.duplicates.is_empty() {
                spans.push(Span::styled(
                    " [!]",
                    Style::default()
                        .fg(theme.conflict)
                        .add_modifier(Modifier::BOLD),
                ));
            }
            ListItem::new(Line::from(spans))
        })
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(tr!("tab-acquire")),
        )
        .highlight_style(
            Style::default()
                .bg(theme.selection_bg)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    let mut state = ListState::default();
    state.select(Some(app.selected_candidate));
    frame.render_stateful_widget(list, panes[0], &mut state);

    let mut lines = Vec::new();
    if let Some(candidate) = app.current_candidate() {
        let m = &candidate.metadata;
        let pcolor = provider_color(&candidate.provider_label, theme);
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}: ", tr!("label-provider")),
                Style::default()
                    .fg(theme.field)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                candidate.provider_label.clone(),
                Style::default().fg(pcolor).add_modifier(Modifier::BOLD),
            ),
        ]));
        if let Some(title) = &m.title {
            lines.push(labeled_colored(&tr!("label-title"), title, theme.field));
        }
        if !m.authors.is_empty() {
            let authors = m
                .authors
                .iter()
                .map(|a| a.display_name())
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(labeled_colored(
                &tr!("label-authors"),
                &authors,
                theme.field,
            ));
        }
        if let Some(date) = m.date {
            lines.push(labeled_colored(
                &tr!("label-year"),
                &date.to_string(),
                theme.field,
            ));
        }
        if let Some(doi) = &m.identifiers.doi {
            lines.push(labeled_colored(&tr!("label-doi"), doi, theme.field));
        }
        if !candidate.duplicates.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                format!("{}:", tr!("label-possible-duplicates")),
                Style::default()
                    .fg(theme.project)
                    .add_modifier(Modifier::BOLD),
            )));
            for dup in &candidate.duplicates {
                let kind = duplicate_strength_label(dup.strength);
                let color = duplicate_strength_color(dup.strength, theme);
                let reasons = format_reasons(&dup.reasons);
                let label = entry_display_label(app, dup.entry_id);
                lines.push(Line::from(vec![
                    Span::styled(format!("  - {kind}: "), Style::default().fg(color)),
                    Span::raw(format!("{label} [{reasons}]")),
                ]));
            }
        }
        match &app.acquire_notice {
            AcquireNotice::Added => {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    tr!("acquire-added"),
                    Style::default().fg(theme.merge),
                )));
            }
            AcquireNotice::DuplicateRefused => {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    tr!("acquire-duplicate-refused"),
                    Style::default().fg(theme.project),
                )));
            }
            AcquireNotice::Error(err) => {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    err.clone(),
                    Style::default().fg(theme.conflict),
                )));
            }
            _ => {}
        }
    }
    let detail = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, panes[1]);
}

fn provider_color(label: &str, theme: Theme) -> Color {
    let lower = label.to_ascii_lowercase();
    if lower.contains("crossref") {
        theme.global
    } else if lower.contains("cairn") {
        theme.project
    } else if lower.contains("zbmath") {
        theme.field
    } else {
        theme.base
    }
}

pub(super) fn query_with_cursor(query: &str, cursor_chars: usize) -> Line<'static> {
    let chars: Vec<char> = query.chars().collect();
    let idx = cursor_chars.min(chars.len());
    let before: String = chars[..idx].iter().collect();
    let cursor_str = chars
        .get(idx)
        .map_or_else(|| " ".to_string(), |c| c.to_string());
    let after: String = if idx < chars.len() {
        chars[idx + 1..].iter().collect()
    } else {
        String::new()
    };
    let mut spans = Vec::new();
    if !before.is_empty() {
        spans.push(Span::raw(before));
    }
    spans.push(Span::styled(
        cursor_str,
        Style::default().add_modifier(Modifier::REVERSED),
    ));
    if !after.is_empty() {
        spans.push(Span::raw(after));
    }
    Line::from(spans)
}
