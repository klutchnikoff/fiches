mod acquire;
mod format;
mod overlays;
mod sync;

pub(crate) use format::diff_metadata_fields;
#[cfg(test)]
pub(crate) use format::inline_diff_spans;

use crate::app::{App, Overlay, Tab};
use acquire::draw_acquire;
use fiches_core::DoctorIssueKind;
use fiches_i18n::tr;
use format::{
    duplicate_strength_label, entry_display_label, format_reasons, labeled_colored,
    project_path_line,
};
use overlays::{draw_help_overlay, draw_preferences_overlay};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs, Wrap};
use sync::{
    draw_field_merge_view, draw_sync_view, project_status_badge, project_status_detail_lines,
};

pub fn draw(app: &App, frame: &mut Frame) {
    let show_search = app.searching || !app.search_query.is_empty();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(if show_search {
            vec![
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(2),
            ]
        } else {
            vec![
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(2),
            ]
        })
        .split(frame.area());

    draw_tabs(app, frame, chunks[0]);
    let (body, status) = if show_search {
        draw_search_bar(app, frame, chunks[1]);
        (chunks[2], chunks[3])
    } else {
        (chunks[1], chunks[2])
    };
    if let Some(mv) = &app.merge_view {
        draw_field_merge_view(mv, app.theme(), frame, body);
        draw_status(app, frame, status);
    } else {
        match app.tab {
            Tab::Library => draw_library(app, frame, body),
            Tab::Projects => draw_projects(app, frame, body),
            Tab::Acquire => draw_acquire(app, frame, body),
            Tab::Doctor => draw_doctor(app, frame, body),
        }
        draw_status(app, frame, status);
    }
    match app.overlay {
        Some(Overlay::Help) => draw_help_overlay(app, frame),
        Some(Overlay::Preferences) => draw_preferences_overlay(app, frame),
        None => {}
    }
}

fn draw_search_bar(app: &App, frame: &mut Frame, area: Rect) {
    let theme = app.theme();
    let cursor = if app.searching { "_" } else { "" };
    let border_style = if app.searching {
        Style::default().fg(theme.accent)
    } else {
        Style::default()
    };
    let widget = Paragraph::new(format!("/{}{cursor}", app.search_query)).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(border_style)
            .title(tr!("label-search")),
    );
    frame.render_widget(widget, area);
}

fn draw_tabs(app: &App, frame: &mut Frame, area: Rect) {
    let theme = app.theme();
    let titles = [
        tr!("tab-library"),
        tr!("tab-projects"),
        tr!("tab-acquire"),
        tr!("tab-doctor"),
    ];
    let tabs = Tabs::new(titles)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(tr!("app-title")),
        )
        .select(app.tab.index())
        .highlight_style(
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        );
    frame.render_widget(tabs, area);
}

fn draw_library(app: &App, frame: &mut Frame, area: Rect) {
    let theme = app.theme();
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(area);

    let filtered = app.filtered_entries();
    let list_title = if app.search_query.trim().is_empty() {
        tr!("tab-library")
    } else {
        format!(
            "{} ({}/{})",
            tr!("tab-library"),
            filtered.len(),
            app.entries.len()
        )
    };

    if filtered.is_empty() {
        let message = if app.entries.is_empty() {
            tr!("empty-library")
        } else {
            tr!("empty-search")
        };
        render_empty_pair(frame, panes[0], panes[1], list_title, message);
        return;
    }

    let items: Vec<ListItem> = filtered
        .iter()
        .map(|entry| {
            let mut spans = Vec::new();
            if let Some(first) = entry.metadata.authors.first() {
                spans.push(Span::styled(
                    first.family.clone(),
                    Style::default().fg(theme.global),
                ));
                if entry.metadata.authors.len() > 1 {
                    spans.push(Span::styled(" ...", Style::default().fg(theme.muted)));
                }
                spans.push(Span::raw(" "));
            }
            if let Some(date) = entry.metadata.date {
                spans.push(Span::styled(
                    format!("({}) ", date.year),
                    Style::default().fg(theme.base),
                ));
            }
            let untitled = tr!("label-untitled");
            let title = entry.metadata.title.as_deref().unwrap_or(&untitled);
            spans.push(Span::raw(title.to_string()));
            ListItem::new(Line::from(spans))
        })
        .collect();
    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(list_title))
        .highlight_style(
            Style::default()
                .bg(theme.selection_bg)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    let mut state = ListState::default();
    state.select(Some(app.selected_entry));
    frame.render_stateful_widget(list, panes[0], &mut state);

    let mut lines = Vec::new();
    if let Some(entry) = app.current_entry() {
        let m = &entry.metadata;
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
        lines.push(labeled_colored(
            &tr!("label-type"),
            &format!("{:?}", m.entry_type),
            theme.field,
        ));
        if let Some(pages) = &m.page_range {
            lines.push(labeled_colored(&tr!("label-pages"), pages, theme.field));
        }
        if let Some(doi) = &m.identifiers.doi {
            lines.push(labeled_colored(&tr!("label-doi"), doi, theme.field));
        }

        let usages = app.projects_for_entry(entry.id);
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("{}:", tr!("label-used-in")),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )));
        if usages.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("  {}", tr!("empty-used-in")),
                Style::default().fg(theme.muted),
            )));
        } else {
            let project_label = tr!("label-project");
            let citekey_label = tr!("label-citekey");
            for (idx, (project, citekey)) in usages.iter().enumerate() {
                if idx > 0 {
                    lines.push(Line::from(""));
                }
                lines.push(project_path_line(
                    &project_label,
                    &project.name,
                    &project.bib_path,
                    theme,
                ));
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("    {citekey_label}: "),
                        Style::default().fg(theme.muted),
                    ),
                    Span::raw((*citekey).to_string()),
                ]));
            }
        }
    }
    let right_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(6)])
        .split(panes[1]);
    let detail = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, right_rows[0]);

    let asset_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(right_rows[1]);
    let current_entry = app.current_entry();

    let mut pdf_lines = vec![Line::from(vec![
        Span::styled(
            "<o> ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(tr!("library-add-pdf")),
    ])];
    if let Some(entry) = current_entry {
        if entry.attachments.is_empty() {
            pdf_lines.push(Line::from(Span::styled(
                tr!("library-pdf-empty"),
                Style::default().fg(theme.muted),
            )));
        } else {
            for att in &entry.attachments {
                let name = att
                    .path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("file.pdf");
                pdf_lines.push(Line::from(vec![
                    Span::styled("• ", Style::default().fg(theme.project)),
                    Span::raw(name.to_string()),
                ]));
            }
        }
    }
    frame.render_widget(
        Paragraph::new(pdf_lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(tr!("label-pdfs")),
            )
            .wrap(Wrap { trim: true }),
        asset_cols[0],
    );

    let mut note_lines = vec![Line::from(vec![
        Span::styled(
            "<n> ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(tr!("library-new-note")),
    ])];
    if let Some(entry) = current_entry {
        if entry.notes.is_empty() {
            note_lines.push(Line::from(Span::styled(
                tr!("library-notes-empty"),
                Style::default().fg(theme.muted),
            )));
        } else {
            for note in &entry.notes {
                let name = note
                    .path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("note.md");
                note_lines.push(Line::from(vec![
                    Span::styled("• ", Style::default().fg(theme.global)),
                    Span::raw(name.to_string()),
                ]));
            }
        }
    }
    frame.render_widget(
        Paragraph::new(note_lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(tr!("label-notes")),
            )
            .wrap(Wrap { trim: true }),
        asset_cols[1],
    );

    if app.pdf_editing {
        let extra = app.pdf_completions.len().min(6) as u16;
        let height = 3 + extra + u16::from(app.pdf_error.is_some());
        let popup = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(30),
                Constraint::Length(height),
                Constraint::Min(0),
            ])
            .split(frame.area())[1];
        let popup = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(10),
                Constraint::Percentage(80),
                Constraint::Percentage(10),
            ])
            .split(popup)[1];
        frame.render_widget(ratatui::widgets::Clear, popup);
        let mut content = vec![acquire::query_with_cursor(&app.pdf_input, app.pdf_cursor)];
        let visible_start = app
            .pdf_selected
            .map(|sel| sel.saturating_sub(5))
            .unwrap_or(0);
        for (offset, suggestion) in app
            .pdf_completions
            .iter()
            .enumerate()
            .skip(visible_start)
            .take(6)
        {
            let selected = app.pdf_selected == Some(offset);
            let style = if selected {
                Style::default()
                    .bg(theme.selection_bg)
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.muted)
            };
            let prefix = if selected { "> " } else { "  " };
            content.push(Line::from(Span::styled(
                format!("{prefix}{suggestion}"),
                style,
            )));
        }
        if let Some(err) = &app.pdf_error {
            content.push(Line::from(Span::styled(
                err.clone(),
                Style::default().fg(theme.conflict),
            )));
        }
        frame.render_widget(
            Paragraph::new(content).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.accent))
                    .title(tr!("library-pdf-prompt")),
            ),
            popup,
        );
    }
}

fn draw_projects(app: &App, frame: &mut Frame, area: Rect) {
    if let Some(sync_view) = &app.sync_view {
        draw_sync_view(app, sync_view, frame, area);
        return;
    }

    let theme = app.theme();
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(area);

    if app.projects.is_empty() {
        render_empty_pair(
            frame,
            panes[0],
            panes[1],
            tr!("tab-projects"),
            tr!("empty-projects"),
        );
        return;
    }

    let items: Vec<ListItem> = app
        .projects
        .iter()
        .map(|project| {
            let (badge, color) = project_status_badge(app.project_statuses.get(&project.id), theme);
            ListItem::new(Line::from(vec![
                Span::styled(format!("[{badge}] "), Style::default().fg(color)),
                Span::raw(project.name.clone()),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(tr!("tab-projects")),
        )
        .highlight_style(
            Style::default()
                .bg(theme.selection_bg)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    let mut state = ListState::default();
    state.select(Some(app.selected_project));
    frame.render_stateful_widget(list, panes[0], &mut state);

    let mut lines = Vec::new();
    if let Some(project) = app.current_project() {
        lines.push(labeled_colored(
            &tr!("label-project-path"),
            &project.bib_path.display().to_string(),
            theme.field,
        ));
        if let Some(status) = app.project_statuses.get(&project.id) {
            lines.push(Line::from(""));
            lines.extend(project_status_detail_lines(status, theme));
        }
    }
    let detail = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, panes[1]);
}

fn draw_doctor(app: &App, frame: &mut Frame, area: Rect) {
    let theme = app.theme();
    let content = if app.doctor.is_healthy() {
        vec![Line::from(Span::styled(
            tr!(
                "status-healthy",
                entries = app.doctor.entries_checked,
                projects = app.doctor.projects_checked
            ),
            Style::default().fg(theme.merge),
        ))]
    } else {
        let mut lines = vec![Line::from(Span::styled(
            tr!("status-issues", count = app.doctor.issues.len()),
            Style::default().fg(theme.project),
        ))];
        for issue in &app.doctor.issues {
            let text = match &issue.kind {
                DoctorIssueKind::MissingProjectBib {
                    project_name,
                    bib_path,
                    ..
                } => format!("- {project_name}: {}", bib_path.display()),
                DoctorIssueKind::DanglingProjectMapping {
                    project_name,
                    citekey,
                    ..
                } => format!("- {project_name}: {citekey}"),
                DoctorIssueKind::MissingAttachment { path, .. }
                | DoctorIssueKind::MissingNote { path, .. } => format!("- {}", path.display()),
                DoctorIssueKind::PotentialDuplicate {
                    first,
                    second,
                    strength,
                    reasons,
                } => format!(
                    "- {}: {} <-> {} [{}]",
                    duplicate_strength_label(*strength),
                    entry_display_label(app, *first),
                    entry_display_label(app, *second),
                    format_reasons(reasons),
                ),
            };
            lines.push(Line::from(text));
        }
        lines
    };
    let paragraph = Paragraph::new(content)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(tr!("tab-doctor")),
        )
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn draw_status(app: &App, frame: &mut Frame, area: Rect) {
    let summary = if app.doctor.is_healthy() {
        tr!(
            "status-healthy",
            entries = app.doctor.entries_checked,
            projects = app.doctor.projects_checked
        )
    } else {
        tr!("status-issues", count = app.doctor.issues.len())
    };
    let help = if app.overlay.is_some() {
        tr!("status-help-overlay")
    } else if app.pdf_editing {
        tr!("status-help-pdf-input")
    } else if app.merge_view.is_some() {
        tr!("status-help-merge")
    } else if app.searching {
        tr!("status-help-search")
    } else if app.tab == Tab::Acquire && app.acquire_editing {
        tr!("status-help-acquire-input")
    } else if app.tab == Tab::Acquire {
        tr!("status-help-acquire")
    } else if app.tab == Tab::Projects && app.sync_view.is_some() {
        tr!("status-help-sync")
    } else if app.tab == Tab::Projects {
        tr!("status-help-projects")
    } else {
        tr!("status-help")
    };
    let lines = vec![Line::from(summary), Line::from(help)];
    frame.render_widget(Paragraph::new(lines), area);
}

pub(super) fn render_empty_pair(
    frame: &mut Frame,
    left: Rect,
    right: Rect,
    title: String,
    message: String,
) {
    let empty = Paragraph::new(message)
        .block(Block::default().borders(Borders::ALL).title(title))
        .wrap(Wrap { trim: true });
    frame.render_widget(empty, left);
    let detail = Paragraph::new(tr!("empty-selection"))
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, right);
}
