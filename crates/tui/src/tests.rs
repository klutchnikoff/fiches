use crate::app::{Action, App, Tab};
use crate::ui;
use fiches_core::{DoctorReport, Entry, EntryType, Metadata, PartialDate, Person, ProjectLink};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
    let buffer = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            out.push_str(buffer[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

fn sample_app() -> App {
    let mut meta = Metadata::new(EntryType::Article);
    meta.title = Some("Modular elliptic curves".into());
    meta.authors = vec![Person {
        family: "Wiles".into(),
        given: Some("Andrew".into()),
    }];
    meta.date = Some(PartialDate::new(1995, None, None));
    meta.identifiers.doi = Some("10.2307/2118559".into());
    let entry = Entry::new(meta);
    let entry_id = entry.id;

    let mut project = ProjectLink::new("Paper", "/tmp/paper/refs.bib".into());
    project.link_entry("wiles1995", entry_id, None).unwrap();
    let mut thesis = ProjectLink::new("Thesis", "/tmp/thesis/bib.bib".into());
    thesis.link_entry("Wiles1995a", entry_id, None).unwrap();

    let doctor = DoctorReport {
        entries_checked: 1,
        projects_checked: 2,
        issues: Vec::new(),
    };
    App::from_data(vec![entry], vec![project, thesis], doctor)
}

#[test]
fn renders_all_tabs_without_bidi_isolates() {
    let mut app = sample_app();
    let backend = TestBackend::new(110, 28);
    let mut terminal = Terminal::new(backend).unwrap();

    for (tab, expected) in [
        (Tab::Library, "Modular elliptic curves"),
        (Tab::Library, "/tmp/paper/refs.bib"),
        (Tab::Library, "Key: wiles1995"),
        (Tab::Library, "/tmp/thesis/bib.bib"),
        (Tab::Library, "Key: Wiles1995a"),
        (Tab::Projects, "Paper"),
        (Tab::Doctor, "Healthy: 1 entry, 2 projects"),
    ] {
        app.tab = tab;
        terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
        let screen = buffer_text(&terminal);
        assert!(
            screen.contains(expected),
            "expected {expected:?} in {tab:?} screen:\n{screen}"
        );
        assert!(!screen.contains('\u{2068}') && !screen.contains('\u{2069}'));
    }
}

#[test]
fn keyboard_actions_navigate_tabs_and_quit() {
    let mut app = sample_app();
    assert_eq!(app.tab, Tab::Library);
    app.update(Action::NextTab);
    assert_eq!(app.tab, Tab::Projects);
    app.update(Action::NextTab);
    assert_eq!(app.tab, Tab::Acquire);
    app.update(Action::NextTab);
    assert_eq!(app.tab, Tab::Doctor);
    app.update(Action::PrevTab);
    assert_eq!(app.tab, Tab::Acquire);
    app.update(Action::PrevTab);
    assert_eq!(app.tab, Tab::Projects);
    app.update(Action::Quit);
    assert!(app.should_quit);
}

#[test]
fn live_search_filters_by_title_author_and_local_citekey() {
    let mut app = sample_app();
    let mut second_meta = Metadata::new(EntryType::Book);
    second_meta.title = Some("The Art of Computer Programming".into());
    second_meta.authors = vec![Person {
        family: "Knuth".into(),
        given: Some("Donald".into()),
    }];
    second_meta.date = Some(PartialDate::new(1968, None, None));
    app.entries.push(Entry::new(second_meta));

    app.update(Action::StartSearch);
    assert!(app.searching);
    for ch in "knuth".chars() {
        app.update(Action::SearchInput(ch));
    }
    assert_eq!(app.filtered_entries().len(), 1);
    assert_eq!(
        app.current_entry()
            .and_then(|e| e.metadata.title.as_deref()),
        Some("The Art of Computer Programming")
    );

    let backend = TestBackend::new(110, 28);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    let screen = buffer_text(&terminal);
    assert!(screen.contains("/knuth_"));
    assert!(screen.contains("(1/2)"));

    app.update(Action::ClearSearch);
    assert!(!app.searching);
    assert_eq!(app.filtered_entries().len(), 2);

    // Filtering by project-local citekey works too.
    app.update(Action::StartSearch);
    for ch in "wiles1995a".chars() {
        app.update(Action::SearchInput(ch));
    }
    assert_eq!(app.filtered_entries().len(), 1);
}

#[test]
fn acquire_tab_renders_results_and_duplicate_warnings() {
    use crate::app::AcquiredCandidate;
    use fiches_core::find_matches;

    let mut app = sample_app();
    let existing = app.entries[0].metadata.clone();
    let dups = find_matches(&existing, &app.entries);

    app.update(Action::OpenAcquire);
    assert_eq!(app.tab, Tab::Acquire);
    assert!(app.acquire_editing);
    app.set_acquire_results(
        vec![AcquiredCandidate {
            provider_label: "Crossref".into(),
            metadata: existing,
            duplicates: dups,
        }],
        Vec::new(),
    );
    app.update(Action::AcquireCancelInput);

    let backend = TestBackend::new(110, 28);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    let screen = buffer_text(&terminal);
    assert!(screen.contains("[Crossref] Modular elliptic curves"));
    assert!(screen.contains("Exact duplicate: Modular elliptic curves (1995) [DOI]"));
}

#[test]
fn sync_view_renders_field_level_conflicts_and_staging() {
    use crate::app::{StagedDecision, SyncView};
    use fiches_core::{FieldConflict, SyncAction, SyncItem, SyncPlan, SyncSummary};
    use serde_json::json;

    let mut app = sample_app();
    let project = app.projects[0].clone();
    let entry_id = app.entries[0].id;
    app.tab = Tab::Projects;
    let plan = SyncPlan {
        items: vec![SyncItem {
            citekey: "wiles1995".into(),
            action: SyncAction::Conflict {
                entry_id,
                conflicts: vec![FieldConflict {
                    field: "page_range".into(),
                    base: json!("443-551"),
                    library: json!("443-552"),
                    project: json!("444-551"),
                }],
            },
        }],
        summary: SyncSummary {
            conflicts: 1,
            ..SyncSummary::default()
        },
    };
    app.sync_view = Some(SyncView::from_plan(
        project.id,
        project.name,
        String::new(),
        plan,
    ));

    let backend = TestBackend::new(110, 28);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    let screen = buffer_text(&terminal);
    assert!(screen.contains("[Conflict] wiles1995"));
    assert!(screen.contains("page_range"));
    assert!(screen.contains("Base: 443-551"));
    assert!(screen.contains("Global: 443-552"));
    assert!(screen.contains("Project: 444-551"));
    assert!(screen.contains("<g> Global → Project"));
    assert!(screen.contains("<p> Project → Global"));
    assert!(!screen.contains("Some("));

    // Staging updates the left badge immediately without touching disk.
    assert!(app.sync_view.as_ref().unwrap().has_unresolved_conflicts());
    app.update(Action::StageGlobalToProject);
    assert_eq!(
        app.sync_view.as_ref().unwrap().decisions.get("wiles1995"),
        Some(&StagedDecision::UseGlobalToProject)
    );
    assert!(!app.sync_view.as_ref().unwrap().has_unresolved_conflicts());
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    assert!(buffer_text(&terminal).contains("[→ Project] wiles1995"));
}

#[test]
fn inline_diff_highlights_only_the_changed_segment() {
    use ratatui::style::Color;

    let (old_spans, new_spans) = ui::inline_diff_spans(
        "Nonparametric Regression",
        "Nonparametric R egression",
        Color::Blue,
        Color::Yellow,
    );
    assert_eq!(old_spans[0].content, "Nonparametric R");
    assert_eq!(old_spans[1].content, "egression");
    assert_eq!(new_spans[0].content, "Nonparametric R");
    assert_eq!(new_spans[1].content, " ");
    assert_eq!(new_spans[2].content, "egression");
}

#[test]
fn projects_tab_surfaces_conflicts_and_pending_changes() {
    use crate::app::ProjectStatus;
    use fiches_core::SyncSummary;

    let mut app = sample_app();
    let paper_id = app.projects[0].id;
    let thesis_id = app.projects[1].id;
    app.project_statuses.insert(
        paper_id,
        ProjectStatus::Summary {
            summary: SyncSummary {
                conflicts: 1,
                pull_from_project: 2,
                ..SyncSummary::default()
            },
            possible_duplicates: 0,
        },
    );
    app.project_statuses.insert(
        thesis_id,
        ProjectStatus::Summary {
            summary: SyncSummary::default(),
            possible_duplicates: 0,
        },
    );
    app.tab = Tab::Projects;

    let backend = TestBackend::new(110, 28);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    let screen = buffer_text(&terminal);
    assert!(screen.contains("[1 conflict] Paper"));
    assert!(screen.contains("[OK] Thesis"));
    assert!(screen.contains("1 conflict to resolve"));
    assert!(screen.contains("2 changes to import from project to global"));
}

#[test]
fn three_pane_field_merge_mixes_global_and_project_fields() {
    use crate::merge::FieldMergeView;

    let mut app = sample_app();
    let global_meta = app.entries[0].metadata.clone();
    let mut project_meta = global_meta.clone();
    project_meta.title = Some("Modular Elliptic Curves (Project)".into());
    project_meta.page_range = Some("443-552".into());

    app.merge_view = Some(FieldMergeView::new(
        "wiles1995".into(),
        global_meta,
        project_meta,
        None,
        ui::diff_metadata_fields,
    ));

    let backend = TestBackend::new(120, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    let screen = buffer_text(&terminal);
    assert!(screen.contains("Global"));
    assert!(screen.contains("Result — wiles1995"));
    assert!(screen.contains("Project"));
    assert!(screen.contains("(choose ← or →)"));

    // Pick Global for title, move down, pick Project for page_range.
    app.update(Action::MergePickGlobal);
    app.update(Action::MoveDown);
    app.update(Action::MergePickProject);

    let mv = app.merge_view.as_ref().unwrap();
    assert!(mv.is_complete());
    let merged = mv.build_merged();
    assert_eq!(merged.title.as_deref(), Some("Modular elliptic curves"));
    assert_eq!(merged.page_range.as_deref(), Some("443-552"));
}

#[test]
fn help_and_preferences_overlays_render_and_toggle_theme() {
    use crate::app::Overlay;
    use crate::theme::ThemeId;

    let mut app = sample_app();
    let backend = TestBackend::new(100, 28);
    let mut terminal = Terminal::new(backend).unwrap();

    // Help overlay renders global and contextual shortcuts.
    app.update(Action::ToggleHelp);
    assert_eq!(app.overlay, Some(Overlay::Help));
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    let help_screen = buffer_text(&terminal);
    assert!(help_screen.contains("Keyboard shortcuts"));
    assert!(help_screen.contains("Open preferences"));

    // Preferences overlay opens with `,` and cycles theme without touching global locale.
    app.update(Action::TogglePreferences);
    assert_eq!(app.overlay, Some(Overlay::Preferences));
    assert_eq!(app.theme_id, ThemeId::TokyoNight);
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    let prefs_screen = buffer_text(&terminal);
    assert!(prefs_screen.contains("Preferences"));
    assert!(prefs_screen.contains("Tokyo Night"));

    app.update(Action::OverlayNextValue);
    assert_eq!(app.theme_id, ThemeId::Nord);
    terminal.draw(|frame| ui::draw(&app, frame)).unwrap();
    let prefs_nord = buffer_text(&terminal);
    assert!(prefs_nord.contains("Nord"));

    app.update(Action::CloseOverlay);
    assert_eq!(app.overlay, None);
}

#[test]
fn acquire_query_editor_supports_cursor_movement_and_utf8() {
    let mut app = sample_app();
    app.update(Action::OpenAcquire);
    for ch in ['é', 'c', 'l', 'a'] {
        app.update(Action::AcquireInput(ch));
    }
    assert_eq!(app.acquire_query, "écla");
    assert_eq!(app.acquire_cursor, 4);

    app.update(Action::AcquireCursorLeft);
    app.update(Action::AcquireCursorLeft);
    app.update(Action::AcquireInput('o'));
    assert_eq!(app.acquire_query, "écola");

    app.update(Action::AcquireCursorHome);
    app.update(Action::AcquireDelete);
    assert_eq!(app.acquire_query, "cola");

    app.update(Action::AcquireCursorEnd);
    app.update(Action::AcquireBackspace);
    assert_eq!(app.acquire_query, "col");
}

#[test]
fn auto_detects_linked_project_from_subdir_within_git_root() {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = std::env::temp_dir().join(format!("fiches-autodetect-{nanos}"));
    let repo = base.join("paper");
    let sub = repo.join("sections");
    let other = base.join("unrelated");
    fs::create_dir_all(repo.join(".git")).unwrap();
    fs::create_dir_all(&sub).unwrap();
    fs::create_dir_all(&other).unwrap();
    let bib = repo.join("refs.bib");
    fs::write(&bib, "").unwrap();

    let mut app = sample_app();
    app.projects.push(ProjectLink::new("Detected", bib.clone()));
    let expected_idx = app.projects.len() - 1;

    // Launching outside the repo leaves the Library tab selected.
    app.focus_project_for_cwd(&other);
    assert_eq!(app.tab, Tab::Library);

    // Launching inside a subdirectory of the Git repo focuses the linked project.
    app.focus_project_for_cwd(&sub);
    assert_eq!(app.tab, Tab::Projects);
    assert_eq!(app.selected_project, expected_idx);

    let _ = fs::remove_dir_all(&base);
}
