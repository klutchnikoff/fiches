use crate::app::{AcquireNotice, App, ProjectStatus, StagedDecision, SyncNotice, SyncView, Tab};
use crate::merge::{FieldChoice, FieldMergeView, differing_field_count};
use crate::theme::Theme;
use fiches_core::{DoctorIssueKind, EntryId, MatchReason, MatchStrength, SyncAction};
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
    if let Some(mv) = &app.merge_view {
        draw_field_merge_view(mv, frame, body);
        draw_status(app, frame, status);
        return;
    }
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
    let theme = Theme::tokyo_night();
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
    let theme = Theme::tokyo_night();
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
    let theme = Theme::tokyo_night();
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
                        Style::default().fg(theme.muted),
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
    if let Some(sync_view) = &app.sync_view {
        draw_sync_view(app, sync_view, frame, area);
        return;
    }

    let theme = Theme::tokyo_night();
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
        lines.push(labeled(
            &tr!("label-project-path"),
            &project.bib_path.display().to_string(),
        ));
        lines.push(Line::from(tr!(
            "label-mappings",
            count = project.mappings.len()
        )));
        if let Some(status) = app.project_statuses.get(&project.id) {
            lines.push(Line::from(""));
            lines.push(project_status_detail_line(status, theme));
        }
    }
    let detail = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, panes[1]);
}

fn project_status_badge(status: Option<&ProjectStatus>, theme: Theme) -> (String, Color) {
    match status {
        None | Some(ProjectStatus::Missing) => (tr!("label-status-missing"), theme.conflict),
        Some(ProjectStatus::ParseError(_)) => (tr!("label-status-error"), theme.conflict),
        Some(ProjectStatus::Summary(s)) if s.conflicts > 0 => (
            tr!("label-status-conflicts", count = s.conflicts),
            theme.conflict,
        ),
        Some(ProjectStatus::Summary(s)) => {
            let pending = ProjectStatus::pending_changes(s);
            if pending > 0 {
                (tr!("label-status-changes", count = pending), theme.project)
            } else {
                (tr!("label-status-ok"), theme.merge)
            }
        }
    }
}

fn project_status_detail_line(status: &ProjectStatus, theme: Theme) -> Line<'static> {
    let mut spans = vec![Span::styled(
        format!("{}: ", tr!("label-sync-status")),
        Style::default().add_modifier(Modifier::BOLD),
    )];
    match status {
        ProjectStatus::Missing => {
            spans.push(Span::styled(
                tr!("label-status-missing"),
                Style::default().fg(theme.conflict),
            ));
        }
        ProjectStatus::ParseError(err) => {
            spans.push(Span::styled(
                err.clone(),
                Style::default().fg(theme.conflict),
            ));
        }
        ProjectStatus::Summary(s) => {
            let pending = ProjectStatus::pending_changes(s);
            if s.conflicts == 0 && pending == 0 {
                spans.push(Span::styled(
                    tr!("sync-clean"),
                    Style::default().fg(theme.merge),
                ));
            } else {
                if s.conflicts > 0 {
                    spans.push(Span::styled(
                        format!("{}  ", tr!("label-status-conflicts", count = s.conflicts)),
                        Style::default()
                            .fg(theme.conflict)
                            .add_modifier(Modifier::BOLD),
                    ));
                }
                if s.pull_from_project > 0 {
                    spans.push(Span::styled(
                        format!("{} {}  ", s.pull_from_project, tr!("sync-badge-to-global")),
                        Style::default().fg(theme.global),
                    ));
                }
                if s.push_to_project > 0 {
                    spans.push(Span::styled(
                        format!("{} {}  ", s.push_to_project, tr!("sync-badge-to-project")),
                        Style::default().fg(theme.project),
                    ));
                }
                if s.merged > 0 {
                    spans.push(Span::styled(
                        format!("{} {}  ", s.merged, tr!("sync-badge-merged")),
                        Style::default().fg(theme.merge),
                    ));
                }
                if s.new_in_project > 0 {
                    spans.push(Span::styled(
                        format!("{} {}  ", s.new_in_project, tr!("sync-badge-new")),
                        Style::default().fg(theme.project),
                    ));
                }
            }
        }
    }
    Line::from(spans)
}

fn draw_sync_view(app: &App, view: &SyncView, frame: &mut Frame, area: Rect) {
    let theme = Theme::tokyo_night();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    let s = &view.plan.summary;
    let summary_text = tr!(
        "sync-summary",
        unchanged = s.unchanged,
        merged = s.merged,
        pull = s.pull_from_project,
        push = s.push_to_project,
        conflicts = s.conflicts,
        new = s.new_in_project
    );
    let header_title = format!("{} — {}", tr!("sync-title"), view.project_name);
    let header = Paragraph::new(summary_text)
        .block(Block::default().borders(Borders::ALL).title(header_title));
    frame.render_widget(header, rows[0]);

    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(rows[1]);

    let visible = view.visible_items();
    if visible.is_empty() {
        let message = match &view.notice {
            SyncNotice::Applied => tr!("sync-applied"),
            SyncNotice::Error(err) => err.clone(),
            _ => tr!("sync-clean"),
        };
        let empty = Paragraph::new(message)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(tr!("sync-title")),
            )
            .wrap(Wrap { trim: true });
        frame.render_widget(empty, panes[0]);
        frame.render_widget(
            Paragraph::new("").block(Block::default().borders(Borders::ALL)),
            panes[1],
        );
        return;
    }

    let items: Vec<ListItem> = visible
        .iter()
        .map(|item| {
            let (tag, color) = sync_item_badge(view, item);
            ListItem::new(Line::from(vec![
                Span::styled(format!("[{tag}] "), Style::default().fg(color)),
                Span::raw(item.citekey.clone()),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(tr!("sync-title")),
        )
        .highlight_style(
            Style::default()
                .bg(theme.selection_bg)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");
    let mut state = ListState::default();
    state.select(Some(view.selected));
    frame.render_stateful_widget(list, panes[0], &mut state);

    let mut lines = Vec::new();
    let mut show_stage_actions = false;
    let mut show_field_merge = false;
    if let Some(item) = view.current_item() {
        lines.push(labeled(&tr!("label-citekey"), &item.citekey));
        lines.push(Line::from(""));

        match &item.action {
            SyncAction::Conflict {
                entry_id,
                conflicts,
                ..
            } => {
                show_stage_actions = true;
                show_field_merge = conflicts.len() >= 2
                    || app
                        .entries
                        .iter()
                        .find(|e| e.id == *entry_id)
                        .is_some_and(|e| {
                            fiches_core::parse_bib(&view.bib_source)
                                .ok()
                                .and_then(|recs| {
                                    recs.into_iter().find(|r| r.citekey == item.citekey)
                                })
                                .is_some_and(|r| {
                                    differing_field_count(&e.metadata, &r.metadata) >= 2
                                })
                        });
                for conflict in conflicts {
                    lines.push(Line::from(Span::styled(
                        conflict.field.clone(),
                        Style::default()
                            .fg(theme.field)
                            .add_modifier(Modifier::BOLD),
                    )));
                    let base_s = format_json_value(&conflict.base);
                    let lib_s = format_json_value(&conflict.library);
                    let proj_s = format_json_value(&conflict.project);
                    let (base_spans, lib_spans) =
                        inline_diff_spans(&base_s, &lib_s, theme.base, theme.global);
                    let (_, proj_spans) =
                        inline_diff_spans(&base_s, &proj_s, theme.base, theme.project);
                    lines.push(colored_spans_line(
                        &tr!("sync-label-base"),
                        theme.base,
                        base_spans,
                    ));
                    lines.push(colored_spans_line(
                        &tr!("sync-label-library"),
                        theme.global,
                        lib_spans,
                    ));
                    lines.push(colored_spans_line(
                        &tr!("sync-label-project"),
                        theme.project,
                        proj_spans,
                    ));
                    lines.push(Line::from(""));
                }
            }
            SyncAction::NewInProject {
                metadata,
                suggested_entry_ids,
            } => {
                if let Some(title) = &metadata.title {
                    lines.push(labeled(&tr!("label-title"), title));
                }
                if let Some(date) = metadata.date {
                    lines.push(labeled(&tr!("label-year"), &date.to_string()));
                }
                if !suggested_entry_ids.is_empty() {
                    lines.push(Line::from(""));
                    lines.push(Line::from(Span::styled(
                        format!("{}:", tr!("label-possible-duplicates")),
                        Style::default()
                            .fg(theme.project)
                            .add_modifier(Modifier::BOLD),
                    )));
                    for id in suggested_entry_ids {
                        lines.push(Line::from(format!("  - {}", entry_display_label(app, *id))));
                    }
                }
            }
            SyncAction::PullFromProject {
                entry_id, metadata, ..
            }
            | SyncAction::PushToProject {
                entry_id, metadata, ..
            }
            | SyncAction::Merged {
                entry_id,
                merged: metadata,
                ..
            } => {
                show_stage_actions = true;
                let reference = app
                    .projects
                    .iter()
                    .find(|p| p.id == view.project_id)
                    .and_then(|p| p.mappings.get(&item.citekey))
                    .and_then(|link| link.base.as_ref().map(|b| &b.metadata))
                    .or_else(|| {
                        app.entries
                            .iter()
                            .find(|e| e.id == *entry_id)
                            .map(|e| &e.metadata)
                    });
                if let Some(before) = reference {
                    let diffs = diff_metadata_fields(before, metadata);
                    show_field_merge = diffs.len() >= 2;
                    if !diffs.is_empty() {
                        for (field, old_val, new_val) in diffs {
                            lines.push(Line::from(Span::styled(
                                field,
                                Style::default()
                                    .fg(theme.field)
                                    .add_modifier(Modifier::BOLD),
                            )));
                            let (old_label, old_color, target_label, target_color) =
                                match &item.action {
                                    SyncAction::PullFromProject { .. } => (
                                        tr!("sync-label-library"),
                                        theme.global,
                                        tr!("sync-label-project"),
                                        theme.project,
                                    ),
                                    SyncAction::PushToProject { .. } => (
                                        tr!("sync-label-project"),
                                        theme.project,
                                        tr!("sync-label-library"),
                                        theme.global,
                                    ),
                                    _ => (
                                        tr!("sync-label-base"),
                                        theme.base,
                                        tr!("sync-badge-merged"),
                                        theme.merge,
                                    ),
                                };
                            let (old_spans, new_spans) =
                                inline_diff_spans(&old_val, &new_val, old_color, target_color);
                            lines.push(colored_spans_line(&old_label, old_color, old_spans));
                            lines.push(colored_spans_line(&target_label, target_color, new_spans));
                            lines.push(Line::from(""));
                        }
                    } else if let Some(title) = &metadata.title {
                        lines.push(labeled(&tr!("label-title"), title));
                    }
                } else if let Some(title) = &metadata.title {
                    lines.push(labeled(&tr!("label-title"), title));
                }
            }
            SyncAction::MissingFromProject { entry_id }
            | SyncAction::MissingFromLibrary { entry_id } => {
                lines.push(Line::from(entry_display_label(app, *entry_id)));
            }
            SyncAction::Unchanged { .. } => {}
        }
    }
    if show_stage_actions {
        lines.push(Line::from(vec![
            Span::styled("<g> ", Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(tr!("sync-label-library"), Style::default().fg(theme.global)),
            Span::raw(" → "),
            Span::styled(
                tr!("sync-label-project"),
                Style::default().fg(theme.project),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("<p> ", Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(
                tr!("sync-label-project"),
                Style::default().fg(theme.project),
            ),
            Span::raw(" → "),
            Span::styled(tr!("sync-label-library"), Style::default().fg(theme.global)),
        ]));
        lines.push(Line::from(vec![
            Span::styled("<i> ", Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(tr!("sync-action-ignore"), Style::default().fg(theme.muted)),
        ]));
        if show_field_merge {
            lines.push(Line::from(vec![
                Span::styled("<m> ", Style::default().add_modifier(Modifier::BOLD)),
                Span::styled(
                    tr!("sync-action-merge-fields"),
                    Style::default().fg(theme.merge),
                ),
            ]));
        }
    }
    match &view.notice {
        SyncNotice::Applied => {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                tr!("sync-applied"),
                Style::default().fg(theme.merge),
            )));
        }
        SyncNotice::ConflictRefused => {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                tr!("sync-conflict-refused"),
                Style::default().fg(theme.conflict),
            )));
        }
        SyncNotice::Error(err) => {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                err.clone(),
                Style::default().fg(theme.conflict),
            )));
        }
        SyncNotice::None => {}
    }

    let detail = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, panes[1]);
}

pub(crate) fn diff_metadata_fields(
    before: &fiches_core::Metadata,
    after: &fiches_core::Metadata,
) -> Vec<(&'static str, String, String)> {
    let mut diffs = Vec::new();
    macro_rules! check {
        ($field:ident, $fmt:expr) => {
            if before.$field != after.$field {
                diffs.push((
                    stringify!($field),
                    $fmt(&before.$field),
                    $fmt(&after.$field),
                ));
            }
        };
    }
    check!(entry_type, |v: &fiches_core::EntryType| format!("{v:?}"));
    check!(title, fmt_opt_str);
    check!(authors, fmt_people);
    check!(editors, fmt_people);
    check!(date, fmt_opt_date);
    check!(container, fmt_opt_container);
    check!(publisher, fmt_opt_publisher);
    check!(page_range, fmt_opt_str);
    check!(volume, fmt_opt_str);
    check!(issue, fmt_opt_str);
    check!(edition, fmt_opt_str);
    check!(version, fmt_opt_str);
    check!(language, fmt_opt_str);
    check!(url, fmt_opt_str);
    check!(identifiers, fmt_identifiers);
    diffs
}

fn fmt_opt_str(value: &Option<String>) -> String {
    value
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("—")
        .to_string()
}

fn fmt_people(people: &[fiches_core::Person]) -> String {
    if people.is_empty() {
        return "—".to_string();
    }
    people
        .iter()
        .map(fiches_core::Person::display_name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn fmt_opt_date(date: &Option<fiches_core::PartialDate>) -> String {
    date.map(|d| d.to_string())
        .unwrap_or_else(|| "—".to_string())
}

fn fmt_opt_publisher(publisher: &Option<fiches_core::Publisher>) -> String {
    match publisher {
        None => "—".to_string(),
        Some(p) => match &p.location {
            Some(loc) => format!("{}, {loc}", p.name),
            None => p.name.clone(),
        },
    }
}

fn fmt_opt_container(container: &Option<fiches_core::Container>) -> String {
    let Some(c) = container else {
        return "—".to_string();
    };
    let mut parts = Vec::new();
    if let Some(title) = &c.title {
        parts.push(title.clone());
    }
    if let Some(vol) = &c.volume {
        parts.push(format!("vol. {vol}"));
    }
    if let Some(issue) = &c.issue {
        parts.push(format!("no. {issue}"));
    }
    if let Some(pub_) = &c.publisher {
        parts.push(pub_.name.clone());
    }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(", ")
    }
}

fn fmt_identifiers(ids: &fiches_core::Identifiers) -> String {
    let mut parts = Vec::new();
    for (label, value) in [
        ("DOI", &ids.doi),
        ("ISBN", &ids.isbn),
        ("ISSN", &ids.issn),
        ("arXiv", &ids.arxiv),
        ("zbMATH", &ids.zbmath),
        ("Cairn", &ids.cairn),
        ("HAL", &ids.hal),
    ] {
        if let Some(v) = value {
            parts.push(format!("{label}: {v}"));
        }
    }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(", ")
    }
}

fn format_json_value(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => "—".to_string(),
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn sync_item_badge(view: &SyncView, item: &fiches_core::SyncItem) -> (String, Color) {
    let theme = Theme::tokyo_night();
    if let Some(decision) = view.decisions.get(&item.citekey) {
        return match decision {
            StagedDecision::UseProjectToGlobal => (tr!("sync-badge-to-global"), theme.global),
            StagedDecision::UseGlobalToProject => (tr!("sync-badge-to-project"), theme.project),
            StagedDecision::Merge => (tr!("sync-badge-merged"), theme.merge),
            StagedDecision::Ignore => (tr!("sync-badge-ignored"), theme.muted),
            StagedDecision::UnresolvedConflict => (tr!("sync-badge-conflict"), theme.conflict),
        };
    }
    match &item.action {
        SyncAction::NewInProject { .. } => (tr!("sync-badge-new"), theme.project),
        SyncAction::MissingFromProject { .. } => (tr!("sync-badge-missing-project"), theme.project),
        SyncAction::MissingFromLibrary { .. } => (tr!("sync-badge-missing-library"), theme.global),
        _ => (String::new(), Color::Reset),
    }
}

fn colored_spans_line(
    label: &str,
    color: Color,
    mut value_spans: Vec<Span<'static>>,
) -> Line<'static> {
    let mut spans = Vec::with_capacity(value_spans.len() + 1);
    spans.push(Span::styled(
        format!("{label}: "),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    ));
    spans.append(&mut value_spans);
    Line::from(spans)
}

/// Highlight only the differing middle segment between `old` and `new`
/// (common prefix and suffix stay unhighlighted).
pub(crate) fn inline_diff_spans(
    old: &str,
    new: &str,
    old_color: Color,
    new_color: Color,
) -> (Vec<Span<'static>>, Vec<Span<'static>>) {
    let old_chars: Vec<char> = old.chars().collect();
    let new_chars: Vec<char> = new.chars().collect();
    let mut prefix = 0;
    while prefix < old_chars.len()
        && prefix < new_chars.len()
        && old_chars[prefix] == new_chars[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_chars.len() - prefix
        && suffix < new_chars.len() - prefix
        && old_chars[old_chars.len() - 1 - suffix] == new_chars[new_chars.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let build = |chars: &[char], color: Color| {
        let mid_end = chars.len() - suffix;
        let pre: String = chars[..prefix].iter().collect();
        let mid: String = chars[prefix..mid_end].iter().collect();
        let suf: String = chars[mid_end..].iter().collect();
        let mut spans = Vec::new();
        if !pre.is_empty() {
            spans.push(Span::raw(pre));
        }
        if !mid.is_empty() {
            spans.push(Span::styled(
                mid,
                Style::default()
                    .fg(color)
                    .add_modifier(Modifier::REVERSED | Modifier::BOLD),
            ));
        }
        if !suf.is_empty() {
            spans.push(Span::raw(suf));
        }
        spans
    };

    (build(&old_chars, old_color), build(&new_chars, new_color))
}

fn draw_field_merge_view(mv: &FieldMergeView, frame: &mut Frame, area: Rect) {
    let theme = Theme::tokyo_night();
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(33),
            Constraint::Percentage(34),
            Constraint::Percentage(33),
        ])
        .split(area);

    let mut left_lines = Vec::new();
    let mut center_lines = Vec::new();
    let mut right_lines = Vec::new();

    for (idx, row) in mv.rows.iter().enumerate() {
        let is_selected = idx == mv.selected;
        let marker = if is_selected { "> " } else { "  " };
        let field_style = if is_selected {
            Style::default()
                .fg(theme.field)
                .bg(theme.selection_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(theme.field)
                .add_modifier(Modifier::BOLD)
        };

        let (old_spans, new_spans) = inline_diff_spans(
            &row.global_display,
            &row.project_display,
            theme.global,
            theme.project,
        );
        left_lines.push(Line::from(Span::styled(
            format!("{marker}{}", row.field),
            field_style,
        )));
        left_lines.push(Line::from(old_spans));
        left_lines.push(Line::from(""));

        right_lines.push(Line::from(Span::styled(
            format!("{marker}{}", row.field),
            field_style,
        )));
        right_lines.push(Line::from(new_spans));
        right_lines.push(Line::from(""));

        center_lines.push(Line::from(Span::styled(
            format!("{marker}{}", row.field),
            field_style,
        )));
        match row.choice {
            Some(FieldChoice::Global) => {
                center_lines.push(Line::from(vec![
                    Span::styled("← ", Style::default().fg(theme.global)),
                    Span::raw(row.global_display.clone()),
                ]));
            }
            Some(FieldChoice::Project) => {
                center_lines.push(Line::from(vec![
                    Span::styled("→ ", Style::default().fg(theme.project)),
                    Span::raw(row.project_display.clone()),
                ]));
            }
            None => {
                center_lines.push(Line::from(Span::styled(
                    tr!("sync-merge-unselected"),
                    Style::default().fg(theme.conflict),
                )));
            }
        }
        center_lines.push(Line::from(""));
    }

    let left = Paragraph::new(left_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.global))
                .title(tr!("sync-label-library")),
        )
        .wrap(Wrap { trim: true });
    let center = Paragraph::new(center_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.merge))
                .title(format!("{} — {}", tr!("sync-merge-result"), mv.citekey)),
        )
        .wrap(Wrap { trim: true });
    let right = Paragraph::new(right_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.project))
                .title(tr!("sync-label-project")),
        )
        .wrap(Wrap { trim: true });

    frame.render_widget(left, panes[0]);
    frame.render_widget(center, panes[1]);
    frame.render_widget(right, panes[2]);
}

fn draw_acquire(app: &App, frame: &mut Frame, area: Rect) {
    let theme = Theme::tokyo_night();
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

fn draw_doctor(app: &App, frame: &mut Frame, area: Rect) {
    let theme = Theme::tokyo_night();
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
    let help = if app.merge_view.is_some() {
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
    let theme = Theme::tokyo_night();
    match strength {
        MatchStrength::ExactIdentifier => theme.conflict,
        MatchStrength::ProbableMetadata => theme.project,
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
    let theme = Theme::tokyo_night();
    let dim = Style::default().fg(theme.muted);
    let highlight = Style::default()
        .fg(theme.project)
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
