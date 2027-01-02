use super::format::{
    duplicate_strength_color, duplicate_strength_label, entry_display_label, format_reasons,
    labeled,
};
use super::render_empty_pair;
use crate::app::{AcquireNotice, App};
use fiches_i18n::tr;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};

pub(super) fn draw_acquire(app: &App, frame: &mut Frame, area: Rect) {
    let theme = app.theme();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    let cursor = if app.acquire_editing { "_" } else { "" };
    let border_style = if app.acquire_editing {
        Style::default().fg(theme.accent)
    } else {
        Style::default()
    };
    let input = Paragraph::new(format!("{}{cursor}", app.acquire_query)).block(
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
            let dup = if candidate.duplicates.is_empty() {
                ""
            } else {
                " [!]"
            };
            ListItem::new(format!("[{}] {title}{year}{dup}", candidate.provider_label))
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
        lines.push(labeled(&tr!("label-provider"), &candidate.provider_label));
        if let Some(title) = &m.title {
            lines.push(labeled(&tr!("label-title"), title));
        }
        if !m.authors.is_empty() {
            let authors = m
                .authors
                .iter()
                .map(|a| a.display_name())
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(labeled(&tr!("label-authors"), &authors));
        }
        if let Some(date) = m.date {
            lines.push(labeled(&tr!("label-year"), &date.to_string()));
        }
        if let Some(doi) = &m.identifiers.doi {
            lines.push(labeled(&tr!("label-doi"), doi));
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
