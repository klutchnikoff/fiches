mod app;
mod merge;
mod path_complete;
mod prefs;
mod theme;
mod ui;

#[cfg(test)]
mod tests;

use app::{
    AcquireNotice, AcquiredCandidate, Action, App, Overlay, StagedDecision, SyncNotice, SyncView,
    Tab,
};
use bibsource::{Client as SourceClient, ClientConfig, Provider, Search};
use clap::Parser;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use fiches_acquire::to_core_metadata;
use fiches_core::{
    AttachmentRole, Entry, EntryResolution, FsStore, LibraryStore, SyncAction, apply_decisions,
    attach_pdf, create_note, find_matches, parse_bib, plan_sync, resolve_asset_path,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
enum TuiError {
    #[error(transparent)]
    Core(#[from] fiches_core::CoreError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("could not determine default library directory; pass --library")]
    MissingHome,
}

#[derive(Parser)]
#[command(name = "fiches-tui", version, about = "Terminal interface for fiches")]
struct Cli {
    /// Path to the personal fiches library directory.
    #[arg(long, env = "FICHES_LIBRARY")]
    library: Option<PathBuf>,

    /// Optional contact email for Crossref's polite pool.
    #[arg(long, env = "BIBSOURCE_MAILTO")]
    mailto: Option<String>,
}

enum FetchMessage {
    Done {
        results: Vec<AcquiredCandidate>,
        issues: Vec<String>,
    },
    Failed(String),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), TuiError> {
    let library_dir = match cli.library {
        Some(path) => path,
        None => home::home_dir()
            .map(|h| h.join("fiches-library"))
            .ok_or(TuiError::MissingHome)?,
    };
    let prefs_path = prefs::default_prefs_path();
    let loaded_prefs = prefs_path
        .as_deref()
        .map(prefs::load_prefs)
        .unwrap_or_default();
    fiches_i18n::set_language(loaded_prefs.language);

    let store = FsStore::open(library_dir)?;
    let mut app = App::load(&store)?;
    app.theme_id = loaded_prefs.theme;
    app.language_choice = loaded_prefs.language;
    if let Ok(cwd) = std::env::current_dir() {
        app.focus_project_for_cwd(&cwd);
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let loop_result = event_loop(
        &mut terminal,
        &mut app,
        &store,
        cli.mailto,
        prefs_path.as_deref(),
    );

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    loop_result
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    store: &FsStore,
    mailto: Option<String>,
    prefs_path: Option<&std::path::Path>,
) -> Result<(), TuiError> {
    let (tx, rx) = mpsc::channel::<FetchMessage>();

    loop {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                FetchMessage::Done {
                    mut results,
                    issues,
                } => {
                    for candidate in &mut results {
                        candidate.duplicates = find_matches(&candidate.metadata, &app.entries);
                    }
                    app.set_acquire_results(results, issues);
                }
                FetchMessage::Failed(err) => {
                    app.acquire_notice = AcquireNotice::Error(err);
                }
            }
        }

        terminal.draw(|frame| ui::draw(app, frame))?;
        if event::poll(Duration::from_millis(120))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && let Some(action) = map_key(key.code, app)
        {
            match action {
                Action::SubmitAcquire => {
                    let query = app.acquire_query.trim().to_string();
                    if !query.is_empty() {
                        app.acquire_editing = false;
                        app.acquire_notice = AcquireNotice::Loading;
                        spawn_fetch(query, mailto.clone(), tx.clone());
                    }
                }
                Action::AddSelectedCandidate => {
                    if let Some(candidate) = app.current_candidate() {
                        if !candidate.duplicates.is_empty() {
                            app.acquire_notice = AcquireNotice::DuplicateRefused;
                        } else {
                            let entry = Entry::new(candidate.metadata.clone());
                            store.save_entry(&entry)?;
                            app.reload(store)?;
                            app.acquire_notice = AcquireNotice::Added;
                        }
                    } else {
                        app.acquire_editing = true;
                    }
                }
                Action::InspectProjectSync => {
                    if let Some(project) = app.current_project().cloned() {
                        match load_sync_view(store, &project) {
                            Ok(view) => app.sync_view = Some(view),
                            Err(err) => {
                                let empty_plan = fiches_core::SyncPlan {
                                    items: Vec::new(),
                                    summary: fiches_core::SyncSummary::default(),
                                };
                                let mut view = SyncView::from_plan(
                                    project.id,
                                    project.name,
                                    String::new(),
                                    empty_plan,
                                );
                                view.notice = SyncNotice::Error(err);
                                app.sync_view = Some(view);
                            }
                        }
                    }
                }
                Action::OpenFieldMerge => {
                    open_field_merge(app);
                }
                Action::ApplySync => {
                    apply_staged_sync(store, app)?;
                }
                Action::OpenPdf => {
                    if let Some(entry) = app.current_entry()
                        && let Some(attachment) = entry.attachments.first()
                    {
                        let path = resolve_asset_path(store, &attachment.path);
                        let _ = open_external(&path);
                    }
                }
                Action::OpenNote => {
                    open_or_create_note(terminal, store, app)?;
                }
                Action::SubmitAttachPdf => {
                    if let Some(idx) = app.pdf_selected
                        && let Some(chosen) = app.pdf_completions.get(idx).cloned()
                    {
                        let is_dir = chosen.ends_with('/');
                        app.update(Action::PdfTabComplete);
                        if !is_dir {
                            attach_pdf_from_input(store, app)?;
                        }
                    } else {
                        attach_pdf_from_input(store, app)?;
                    }
                }
                Action::OverlayNextValue | Action::OverlayPrevValue => {
                    app.update(action);
                    if let Some(path) = prefs_path {
                        let _ = prefs::save_prefs(
                            path,
                            &prefs::TuiPrefs {
                                theme: app.theme_id,
                                language: app.language_choice,
                            },
                        );
                    }
                }
                other => app.update(other),
            }
        }
        if app.should_quit {
            return Ok(());
        }
    }
}

fn spawn_fetch(query: String, mailto: Option<String>, tx: mpsc::Sender<FetchMessage>) {
    std::thread::spawn(move || {
        let config = ClientConfig {
            mailto: mailto.filter(|m| !m.trim().is_empty()),
            ..ClientConfig::default()
        };
        let client = match SourceClient::with_config(config) {
            Ok(client) => client,
            Err(err) => {
                let _ = tx.send(FetchMessage::Failed(err.to_string()));
                return;
            }
        };
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(err) => {
                let _ = tx.send(FetchMessage::Failed(err.to_string()));
                return;
            }
        };
        let response = runtime.block_on(client.search(Search {
            query,
            sources: vec![Provider::Zbmath, Provider::Cairn, Provider::Crossref],
            limit: 8,
        }));
        let results = response
            .candidates
            .iter()
            .map(|c| AcquiredCandidate {
                provider_label: c.provider.label().to_string(),
                metadata: to_core_metadata(&c.metadata),
                duplicates: Vec::new(),
            })
            .collect();
        let issues = response.issues.iter().map(ToString::to_string).collect();
        let _ = tx.send(FetchMessage::Done { results, issues });
    });
}

fn apply_staged_sync(store: &FsStore, app: &mut App) -> Result<(), TuiError> {
    let Some(view) = app.sync_view.take() else {
        return Ok(());
    };
    if view.has_unresolved_conflicts() {
        let mut view = view;
        view.notice = SyncNotice::ConflictRefused;
        app.sync_view = Some(view);
        return Ok(());
    }

    let mut project = store.load_project(view.project_id)?;
    let mut decisions: BTreeMap<String, EntryResolution> = BTreeMap::new();
    for item in &view.plan.items {
        let Some(decision) = view.decisions.get(&item.citekey) else {
            continue;
        };
        let mapped = match decision {
            StagedDecision::Ignore | StagedDecision::UnresolvedConflict => EntryResolution::Ignore,
            StagedDecision::UseGlobalToProject => EntryResolution::KeepLibrary,
            StagedDecision::UseProjectToGlobal => EntryResolution::TakeProject,
            StagedDecision::Merge => {
                if let Some(custom) = view.custom_merges.get(&item.citekey) {
                    EntryResolution::Merged(Box::new(custom.clone()))
                } else if let SyncAction::Merged { merged, .. } = &item.action {
                    EntryResolution::Merged(Box::new(merged.clone()))
                } else {
                    EntryResolution::Ignore
                }
            }
        };
        decisions.insert(item.citekey.clone(), mapped);
    }

    match apply_decisions(
        store,
        &mut project,
        &view.bib_source,
        &view.plan,
        &decisions,
    ) {
        Ok(_) => {
            app.reload(store)?;
            if let Ok(mut refreshed) = load_sync_view(store, &project) {
                refreshed.notice = SyncNotice::Applied;
                app.sync_view = Some(refreshed);
            }
        }
        Err(err) => {
            let mut view = view;
            view.notice = SyncNotice::Error(err.to_string());
            app.sync_view = Some(view);
        }
    }
    Ok(())
}

fn open_field_merge(app: &mut App) {
    let Some(view) = app.sync_view.as_ref() else {
        return;
    };
    let Some(item) = view.current_item() else {
        return;
    };
    let entry_id = match &item.action {
        SyncAction::PullFromProject { entry_id, .. }
        | SyncAction::PushToProject { entry_id, .. }
        | SyncAction::Merged { entry_id, .. }
        | SyncAction::Conflict { entry_id, .. } => *entry_id,
        _ => return,
    };
    let Some(global_meta) = app
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .map(|e| e.metadata.clone())
    else {
        return;
    };
    let project_meta = match &item.action {
        SyncAction::PullFromProject { metadata, .. } => Some(metadata.clone()),
        _ => parse_bib(&view.bib_source).ok().and_then(|records| {
            records
                .into_iter()
                .find(|r| r.citekey == item.citekey)
                .map(|r| r.metadata)
        }),
    };
    let Some(project_meta) = project_meta else {
        return;
    };
    if merge::differing_field_count(&global_meta, &project_meta) < 2 {
        return;
    }
    let base_meta = app
        .projects
        .iter()
        .find(|p| p.id == view.project_id)
        .and_then(|p| p.mappings.get(&item.citekey))
        .and_then(|link| link.base.as_ref().map(|b| &b.metadata));
    app.merge_view = Some(merge::FieldMergeView::new(
        item.citekey.clone(),
        global_meta,
        project_meta,
        base_meta,
        ui::diff_metadata_fields,
    ));
}

fn load_sync_view(
    store: &FsStore,
    project: &fiches_core::ProjectLink,
) -> std::result::Result<SyncView, String> {
    let source = fs::read_to_string(&project.bib_path).map_err(|e| e.to_string())?;
    let bib_records = parse_bib(&source).map_err(|e| e.to_string())?;
    let entries = store.list_entries().map_err(|e| e.to_string())?;
    let plan = plan_sync(project, &entries, &bib_records);
    Ok(SyncView::from_plan(
        project.id,
        project.name.clone(),
        source,
        plan,
    ))
}

fn map_key(code: KeyCode, app: &App) -> Option<Action> {
    if let Some(overlay) = app.overlay {
        return match (overlay, code) {
            (_, KeyCode::Esc | KeyCode::Char('q')) => Some(Action::CloseOverlay),
            (Overlay::Help, KeyCode::Char('?')) => Some(Action::ToggleHelp),
            (Overlay::Preferences, KeyCode::Char(',')) => Some(Action::TogglePreferences),
            (Overlay::Preferences, KeyCode::Char('j') | KeyCode::Down) => Some(Action::MoveDown),
            (Overlay::Preferences, KeyCode::Char('k') | KeyCode::Up) => Some(Action::MoveUp),
            (Overlay::Preferences, KeyCode::Right | KeyCode::Enter | KeyCode::Char(' ')) => {
                Some(Action::OverlayNextValue)
            }
            (Overlay::Preferences, KeyCode::Left) => Some(Action::OverlayPrevValue),
            _ => None,
        };
    }
    if app.pdf_editing {
        return match code {
            KeyCode::Esc => Some(Action::PdfCancelInput),
            KeyCode::Enter => Some(Action::SubmitAttachPdf),
            KeyCode::Tab => Some(Action::PdfTabComplete),
            KeyCode::Down => Some(Action::PdfSelectNext),
            KeyCode::Up => Some(Action::PdfSelectPrev),
            KeyCode::Backspace => Some(Action::PdfBackspace),
            KeyCode::Delete => Some(Action::PdfDelete),
            KeyCode::Left => Some(Action::PdfCursorLeft),
            KeyCode::Right => Some(Action::PdfCursorRight),
            KeyCode::Home => Some(Action::PdfCursorHome),
            KeyCode::End => Some(Action::PdfCursorEnd),
            KeyCode::Char(ch) => Some(Action::PdfInput(ch)),
            _ => None,
        };
    }
    if app.searching {
        return match code {
            KeyCode::Esc => Some(Action::ClearSearch),
            KeyCode::Enter => Some(Action::ConfirmSearch),
            KeyCode::Backspace => Some(Action::SearchBackspace),
            KeyCode::Char(ch) => Some(Action::SearchInput(ch)),
            _ => None,
        };
    }
    if app.tab == Tab::Acquire && app.acquire_editing {
        return match code {
            KeyCode::Esc => Some(Action::AcquireCancelInput),
            KeyCode::Enter => Some(Action::SubmitAcquire),
            KeyCode::Backspace => Some(Action::AcquireBackspace),
            KeyCode::Delete => Some(Action::AcquireDelete),
            KeyCode::Left => Some(Action::AcquireCursorLeft),
            KeyCode::Right => Some(Action::AcquireCursorRight),
            KeyCode::Home => Some(Action::AcquireCursorHome),
            KeyCode::End => Some(Action::AcquireCursorEnd),
            KeyCode::Char(ch) => Some(Action::AcquireInput(ch)),
            _ => None,
        };
    }
    if app.tab == Tab::Acquire {
        return match code {
            KeyCode::Char('q') | KeyCode::Esc => Some(Action::Quit),
            KeyCode::Char('?') => Some(Action::ToggleHelp),
            KeyCode::Char(',') => Some(Action::TogglePreferences),
            KeyCode::Tab => Some(Action::NextTab),
            KeyCode::BackTab => Some(Action::PrevTab),
            KeyCode::Char('j') | KeyCode::Down => Some(Action::MoveDown),
            KeyCode::Char('k') | KeyCode::Up => Some(Action::MoveUp),
            KeyCode::Char('i') | KeyCode::Char('/') | KeyCode::Char('a') => {
                Some(Action::FocusAcquireInput)
            }
            KeyCode::Enter => Some(Action::AddSelectedCandidate),
            _ => None,
        };
    }
    if app.merge_view.is_some() {
        return match code {
            KeyCode::Esc => Some(Action::MergeCancel),
            KeyCode::Char('j') | KeyCode::Down => Some(Action::MoveDown),
            KeyCode::Char('k') | KeyCode::Up => Some(Action::MoveUp),
            KeyCode::Left | KeyCode::Char('g') => Some(Action::MergePickGlobal),
            KeyCode::Right | KeyCode::Char('p') => Some(Action::MergePickProject),
            KeyCode::Enter => Some(Action::MergeConfirm),
            _ => None,
        };
    }
    if app.tab == Tab::Projects && app.sync_view.is_some() {
        return match code {
            KeyCode::Esc => Some(Action::CloseSync),
            KeyCode::Char('q') => Some(Action::Quit),
            KeyCode::Char('?') => Some(Action::ToggleHelp),
            KeyCode::Char(',') => Some(Action::TogglePreferences),
            KeyCode::Tab => Some(Action::NextTab),
            KeyCode::BackTab => Some(Action::PrevTab),
            KeyCode::Char('j') | KeyCode::Down => Some(Action::MoveDown),
            KeyCode::Char('k') | KeyCode::Up => Some(Action::MoveUp),
            KeyCode::Char('a') => Some(Action::ApplySync),
            KeyCode::Char('g') => Some(Action::StageGlobalToProject),
            KeyCode::Char('p') => Some(Action::StageProjectToGlobal),
            KeyCode::Char('i') => Some(Action::StageIgnore),
            KeyCode::Char('m') => Some(Action::OpenFieldMerge),
            _ => None,
        };
    }
    if app.tab == Tab::Projects {
        return match code {
            KeyCode::Char('q') | KeyCode::Esc => Some(Action::Quit),
            KeyCode::Char('?') => Some(Action::ToggleHelp),
            KeyCode::Char(',') => Some(Action::TogglePreferences),
            KeyCode::Tab => Some(Action::NextTab),
            KeyCode::BackTab => Some(Action::PrevTab),
            KeyCode::Char('j') | KeyCode::Down => Some(Action::MoveDown),
            KeyCode::Char('k') | KeyCode::Up => Some(Action::MoveUp),
            KeyCode::Char('s') | KeyCode::Enter => Some(Action::InspectProjectSync),
            KeyCode::Char('/') => Some(Action::StartSearch),
            KeyCode::Char('a') => Some(Action::OpenAcquire),
            _ => None,
        };
    }
    match code {
        KeyCode::Char('q') | KeyCode::Esc => Some(Action::Quit),
        KeyCode::Char('?') => Some(Action::ToggleHelp),
        KeyCode::Char(',') => Some(Action::TogglePreferences),
        KeyCode::Tab => Some(Action::NextTab),
        KeyCode::BackTab => Some(Action::PrevTab),
        KeyCode::Char('j') | KeyCode::Down => Some(Action::MoveDown),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::MoveUp),
        KeyCode::Char('/') => Some(Action::StartSearch),
        KeyCode::Char('a') => Some(Action::OpenAcquire),
        KeyCode::Char('o') if app.tab == Tab::Library => Some(Action::StartAttachPdf),
        KeyCode::Char('O') if app.tab == Tab::Library => Some(Action::OpenPdf),
        KeyCode::Char('n') if app.tab == Tab::Library => Some(Action::OpenNote),
        _ => None,
    }
}

fn attach_pdf_from_input(store: &FsStore, app: &mut App) -> Result<(), TuiError> {
    let Some(entry_id) = app.current_entry().map(|e| e.id) else {
        app.pdf_editing = false;
        return Ok(());
    };
    let expanded = path_complete::expand_user_path(&app.pdf_input);
    if expanded.as_os_str().is_empty() {
        app.pdf_editing = false;
        app.pdf_completions.clear();
        app.pdf_error = None;
        return Ok(());
    }
    match attach_pdf(store, entry_id, &expanded, AttachmentRole::Published) {
        Ok(_) => {
            app.reload(store)?;
            app.pdf_editing = false;
            app.pdf_input.clear();
            app.pdf_completions.clear();
            app.pdf_error = None;
        }
        Err(err) => {
            app.pdf_error = Some(err.to_string());
        }
    }
    Ok(())
}

fn open_external(path: &std::path::Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(not(target_os = "macos"))]
    let cmd = "xdg-open";
    std::process::Command::new(cmd).arg(path).spawn()?;
    Ok(())
}

fn open_or_create_note(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    store: &FsStore,
    app: &mut App,
) -> Result<(), TuiError> {
    let Some(entry_id) = app.current_entry().map(|e| e.id) else {
        return Ok(());
    };
    let rel_path = match app.current_entry().and_then(|e| e.notes.first()) {
        Some(note) => note.path.clone(),
        None => {
            let note = create_note(store, entry_id, None)?;
            app.reload(store)?;
            note.path
        }
    };
    let abs_path = resolve_asset_path(store, &rel_path);
    let editor = std::env::var("EDITOR")
        .ok()
        .filter(|e| !e.trim().is_empty())
        .unwrap_or_else(|| "vi".to_string());

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    let mut parts = editor.split_whitespace();
    if let Some(program) = parts.next() {
        let _ = std::process::Command::new(program)
            .args(parts)
            .arg(&abs_path)
            .status();
    }

    let _ = enable_raw_mode();
    let _ = execute!(terminal.backend_mut(), EnterAlternateScreen);
    let _ = terminal.clear();
    Ok(())
}
