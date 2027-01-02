use crate::app::{AcquireNotice, App, Tab};
use fiches_core::{DoctorIssueKind, EntryId, MatchReason, MatchStrength};
use fiches_i18n::tr;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs, Wrap};
use std::path::Path;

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
    match app.tab {
        Tab::Library => draw_library(app, frame, body),
        Tab::Projects => draw_projects(app, frame, body),
        Tab::Acquire => draw_acquire(app, frame, body),
        Tab::Doctor => draw_doctor(app, frame, body),
    }
    draw_status(app, frame, status);
}

fn draw_search_bar(app: &App, frame: &mut Frame, area: Rect) {
    let cursor = if app.searching { "_" } else { "" };
    let border_style = if app.searching {
        Style::default().fg(Color::Cyan)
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
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
    frame.render_widget(tabs, area);
}

fn draw_library(app: &App, frame: &mut Frame, area: Rect) {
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
        let empty = Paragraph::new(message)
            .block(Block::default().borders(Borders::ALL).title(list_title))
            .wrap(Wrap { trim: true });
        frame.render_widget(empty, panes[0]);
        let detail = Paragraph::new(tr!("empty-selection"))
            .block(Block::default().borders(Borders::ALL))
            .wrap(Wrap { trim: true });
        frame.render_widget(detail, panes[1]);
        return;
    }

    let items: Vec<ListItem> = filtered
        .iter()
        .map(|entry| {
            let title = entry.metadata.title.as_deref().unwrap_or("(untitled)");
            let year = entry
                .metadata
                .date
                .map(|d| format!(" ({})", d.year))
                .unwrap_or_default();
            ListItem::new(format!("{title}{year}"))
        })
        .collect();
    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title(list_title))
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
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
        lines.push(labeled(&tr!("label-type"), &format!("{:?}", m.entry_type)));
        if let Some(pages) = &m.page_range {
            lines.push(labeled(&tr!("label-pages"), pages));
        }
        if let Some(doi) = &m.identifiers.doi {
            lines.push(labeled(&tr!("label-doi"), doi));
        }

        let usages = app.projects_for_entry(entry.id);
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("{}:", tr!("label-used-in")),
            Style::default().add_modifier(Modifier::BOLD),
        )));
        if usages.is_empty() {
            lines.push(Line::from(format!("  {}", tr!("empty-used-in"))));
        } else {
            for (project, citekey) in usages {
                lines.push(project_path_line(&project.bib_path));
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("    {}: ", tr!("label-citekey")),
                        Style::default().fg(Color::DarkGray),
                    ),
                    Span::raw(citekey.to_string()),
                ]));
            }
        }
    }
    let detail = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, panes[1]);
}

fn draw_projects(app: &App, frame: &mut Frame, area: Rect) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(area);

    if app.projects.is_empty() {
        let empty = Paragraph::new(tr!("empty-projects"))
            .block(Block::default().borders(Borders::ALL))
            .wrap(Wrap { trim: true });
        frame.render_widget(empty, panes[0]);
        let detail = Paragraph::new(tr!("empty-selection"))
            .block(Block::default().borders(Borders::ALL))
            .wrap(Wrap { trim: true });
        frame.render_widget(detail, panes[1]);
        return;
    }

    let items: Vec<ListItem> = app
        .projects
        .iter()
        .map(|project| {
            let status = if project.bib_path.exists() {
                tr!("label-status-ok")
            } else {
                tr!("label-status-missing")
            };
            ListItem::new(format!("{} [{}]", project.name, status))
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
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    let mut state = ListState::default();
    state.select(Some(app.selected_project));
    frame.render_stateful_widget(list, panes[0], &mut state);

    let mut lines = Vec::new();
    if let Some(project) = app.current_project() {
        lines.push(labeled(
            &tr!("label-project-path"),
            &project.bib_path.display().to_string(),
        ));
        lines.push(Line::from(tr!(
            "label-mappings",
            count = project.mappings.len()
        )));
    }
    let detail = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, panes[1]);
}

fn draw_acquire(app: &App, frame: &mut Frame, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    let cursor = if app.acquire_editing { "_" } else { "" };
    let border_style = if app.acquire_editing {
        Style::default().fg(Color::Cyan)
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
        let empty = Paragraph::new(message)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(tr!("tab-acquire")),
            )
            .wrap(Wrap { trim: true });
        frame.render_widget(empty, panes[0]);
        frame.render_widget(
            Paragraph::new(tr!("empty-selection"))
                .block(Block::default().borders(Borders::ALL))
                .wrap(Wrap { trim: true }),
            panes[1],
        );
        return;
    }

    let items: Vec<ListItem> = app
        .acquire_results
        .iter()
        .map(|candidate| {
            let title = candidate.metadata.title.as_deref().unwrap_or("(untitled)");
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
                .bg(Color::DarkGray)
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
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )));
            for dup in &candidate.duplicates {
                let kind = duplicate_strength_label(dup.strength);
                let color = duplicate_strength_color(dup.strength);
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
                    Style::default().fg(Color::Green),
                )));
            }
            AcquireNotice::DuplicateRefused => {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    tr!("acquire-duplicate-refused"),
                    Style::default().fg(Color::Yellow),
                )));
            }
            AcquireNotice::Error(err) => {
                lines.push(Line::from(""));
                lines.push(Line::from(Span::styled(
                    err.clone(),
                    Style::default().fg(Color::Red),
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

fn draw_doctor(app: &App, frame: &mut Frame, area: Rect) {
    let content = if app.doctor.is_healthy() {
        vec![Line::from(Span::styled(
            tr!(
                "status-healthy",
                entries = app.doctor.entries_checked,
                projects = app.doctor.projects_checked
            ),
            Style::default().fg(Color::Green),
        ))]
    } else {
        let mut lines = vec![Line::from(Span::styled(
            tr!("status-issues", count = app.doctor.issues.len()),
            Style::default().fg(Color::Yellow),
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
    let help = if app.searching {
        tr!("status-help-search")
    } else if app.tab == Tab::Acquire && app.acquire_editing {
        tr!("status-help-acquire-input")
    } else if app.tab == Tab::Acquire {
        tr!("status-help-acquire")
    } else {
        tr!("status-help")
    };
    let lines = vec![Line::from(summary), Line::from(help)];
    frame.render_widget(Paragraph::new(lines), area);
}

fn labeled(label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("{label}: "),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(value.to_string()),
    ])
}

fn entry_display_label(app: &App, id: EntryId) -> String {
    let Some(entry) = app.entries.iter().find(|e| e.id == id) else {
        return id.to_string();
    };
    let title = entry.metadata.title.as_deref().unwrap_or("(untitled)");
    match entry.metadata.date {
        Some(date) => format!("{title} ({})", date.year),
        None => title.to_string(),
    }
}

fn duplicate_strength_label(strength: MatchStrength) -> String {
    match strength {
        MatchStrength::ExactIdentifier => tr!("label-duplicate-exact"),
        MatchStrength::ProbableMetadata => tr!("label-duplicate-possible"),
    }
}

fn duplicate_strength_color(strength: MatchStrength) -> Color {
    match strength {
        MatchStrength::ExactIdentifier => Color::Red,
        MatchStrength::ProbableMetadata => Color::Yellow,
    }
}

fn format_reasons(reasons: &[MatchReason]) -> String {
    reasons
        .iter()
        .map(|reason| match reason {
            MatchReason::Doi => tr!("label-reason-doi"),
            MatchReason::Isbn => tr!("label-reason-isbn"),
            MatchReason::Arxiv => tr!("label-reason-arxiv"),
            MatchReason::Zbmath => tr!("label-reason-zbmath"),
            MatchReason::Cairn => tr!("label-reason-cairn"),
            MatchReason::Hal => tr!("label-reason-hal"),
            MatchReason::TitleAuthorYear => tr!("label-reason-metadata"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Format a project `.bib` path with dimmed prefix/filename and highlighted
/// parent directory name.
fn project_path_line(path: &Path) -> Line<'static> {
    let dim = Style::default().fg(Color::DarkGray);
    let highlight = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);

    let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
        return Line::from(Span::styled(format!("  {}", path.display()), highlight));
    };
    let Some(parent) = path.parent() else {
        return Line::from(Span::styled(format!("  {file_name}"), highlight));
    };
    let Some(dir_name) = parent.file_name().and_then(|s| s.to_str()) else {
        return Line::from(vec![
            Span::styled("  ", dim),
            Span::styled(path.display().to_string(), highlight),
        ]);
    };

    let prefix = match parent.parent().and_then(|p| p.to_str()) {
        Some("") | None => String::new(),
        Some("/") => "/".to_string(),
        Some(p) => format!("{p}/"),
    };
    Line::from(vec![
        Span::styled(format!("  {prefix}"), dim),
        Span::styled(dir_name.to_string(), highlight),
        Span::styled(format!("/{file_name}"), dim),
    ])
}
