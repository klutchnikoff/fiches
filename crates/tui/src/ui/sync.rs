use super::format::{
    colored_spans_line, diff_metadata_fields, entry_display_label, format_json_value,
    inline_diff_spans, labeled,
};
use crate::app::{App, ProjectStatus, StagedDecision, SyncNotice, SyncView};
use crate::merge::{FieldChoice, FieldMergeView, differing_field_count};
use crate::theme::Theme;
use fiches_core::{SyncAction, SyncItem};
use fiches_i18n::tr;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};

pub(super) fn project_status_badge(
    status: Option<&ProjectStatus>,
    theme: Theme,
) -> (String, Color) {
    match status {
        None | Some(ProjectStatus::Missing) => (tr!("label-status-missing"), theme.conflict),
        Some(ProjectStatus::ParseError(_)) => (tr!("label-status-error"), theme.conflict),
        Some(ProjectStatus::Summary { summary: s, .. }) if s.conflicts > 0 => (
            tr!("label-status-conflicts", count = s.conflicts),
            theme.conflict,
        ),
        Some(ProjectStatus::Summary { summary: s, .. }) => {
            let pending = ProjectStatus::pending_changes(s);
            if pending > 0 {
                (tr!("label-status-changes", count = pending), theme.project)
            } else {
                (tr!("label-status-ok"), theme.merge)
            }
        }
    }
}

pub(super) fn project_status_detail_lines(
    status: &ProjectStatus,
    theme: Theme,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    match status {
        ProjectStatus::Missing => {
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{}: ", tr!("label-sync-status")),
                    Style::default()
                        .fg(theme.field)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    tr!("label-status-missing"),
                    Style::default().fg(theme.conflict),
                ),
            ]));
        }
        ProjectStatus::ParseError(err) => {
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{}: ", tr!("label-sync-status")),
                    Style::default()
                        .fg(theme.field)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(err.clone(), Style::default().fg(theme.conflict)),
            ]));
        }
        ProjectStatus::Summary {
            summary: s,
            possible_duplicates,
        } => {
            let linked =
                s.unchanged + s.merged + s.pull_from_project + s.push_to_project + s.conflicts;
            let truly_new = s.new_in_project.saturating_sub(*possible_duplicates);
            let total = linked + s.new_in_project;
            lines.push(Line::from(Span::styled(
                tr!("project-entries-count", count = total),
                Style::default()
                    .fg(theme.field)
                    .add_modifier(Modifier::BOLD),
            )));
            if linked > 0 {
                lines.push(bullet_line(
                    tr!("project-entries-linked", count = linked),
                    theme.global,
                ));
            }
            if *possible_duplicates > 0 {
                lines.push(bullet_line(
                    tr!("project-entries-duplicates", count = *possible_duplicates),
                    theme.project,
                ));
            }
            if truly_new > 0 {
                lines.push(bullet_line(
                    tr!("project-entries-new", count = truly_new),
                    theme.muted,
                ));
            }

            lines.push(Line::from(""));
            let pending = ProjectStatus::pending_changes(s);
            let label = Span::styled(
                format!("{}: ", tr!("label-sync-status")),
                Style::default()
                    .fg(theme.field)
                    .add_modifier(Modifier::BOLD),
            );
            if s.conflicts == 0 && pending == 0 {
                lines.push(Line::from(vec![
                    label,
                    Span::styled(tr!("sync-clean"), Style::default().fg(theme.merge)),
                ]));
            } else {
                lines.push(Line::from(vec![
                    label,
                    Span::styled(
                        tr!("project-status-action-needed"),
                        Style::default().fg(if s.conflicts > 0 {
                            theme.conflict
                        } else {
                            theme.project
                        }),
                    ),
                ]));
                if s.conflicts > 0 {
                    lines.push(bullet_line(
                        tr!("project-action-conflicts", count = s.conflicts),
                        theme.conflict,
                    ));
                }
                if s.pull_from_project > 0 {
                    lines.push(bullet_line(
                        tr!("project-action-pull", count = s.pull_from_project),
                        theme.global,
                    ));
                }
                if s.push_to_project > 0 {
                    lines.push(bullet_line(
                        tr!("project-action-push", count = s.push_to_project),
                        theme.project,
                    ));
                }
                if s.merged > 0 {
                    lines.push(bullet_line(
                        tr!("project-action-merged", count = s.merged),
                        theme.merge,
                    ));
                }
                if s.missing_from_project > 0 {
                    lines.push(bullet_line(
                        tr!(
                            "project-action-missing-project",
                            count = s.missing_from_project
                        ),
                        theme.muted,
                    ));
                }
                if s.missing_from_library > 0 {
                    lines.push(bullet_line(
                        tr!(
                            "project-action-missing-library",
                            count = s.missing_from_library
                        ),
                        theme.conflict,
                    ));
                }
            }
        }
    }
    lines
}

fn bullet_line(text: String, color: Color) -> Line<'static> {
    Line::from(vec![
        Span::raw("  • "),
        Span::styled(text, Style::default().fg(color)),
    ])
}

pub(super) fn draw_sync_view(app: &App, view: &SyncView, frame: &mut Frame, area: Rect) {
    let theme = app.theme();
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
            let (tag, color) = sync_item_badge(view, item, theme);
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

    let lines = build_sync_detail_lines(app, view, theme);
    let detail = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL))
        .wrap(Wrap { trim: true });
    frame.render_widget(detail, panes[1]);
}

fn build_sync_detail_lines(app: &App, view: &SyncView, theme: Theme) -> Vec<Line<'static>> {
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
                    for (field, old_val, new_val) in diffs {
                        lines.push(Line::from(Span::styled(
                            field.as_str(),
                            Style::default()
                                .fg(theme.field)
                                .add_modifier(Modifier::BOLD),
                        )));
                        let (old_label, old_color, target_label, target_color) = match &item.action
                        {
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

    lines
}

fn sync_item_badge(view: &SyncView, item: &SyncItem, theme: Theme) -> (String, Color) {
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

pub(super) fn draw_field_merge_view(
    mv: &FieldMergeView,
    theme: Theme,
    frame: &mut Frame,
    area: Rect,
) {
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
