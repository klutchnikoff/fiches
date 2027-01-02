mod app;
mod convert;
mod ui;

#[cfg(test)]
mod tests;

use app::{AcquireNotice, AcquiredCandidate, Action, App, Tab};
use bibsource::{Client as SourceClient, ClientConfig, Provider, Search};
use clap::Parser;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use fiches_core::{Entry, FsStore, LibraryStore, find_matches};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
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
    let store = FsStore::open(library_dir)?;
    let mut app = App::load(&store)?;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let loop_result = event_loop(&mut terminal, &mut app, &store, cli.mailto);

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
                metadata: convert::to_core_metadata(&c.metadata),
                duplicates: Vec::new(),
            })
            .collect();
        let issues = response.issues.iter().map(ToString::to_string).collect();
        let _ = tx.send(FetchMessage::Done { results, issues });
    });
}

fn map_key(code: KeyCode, app: &App) -> Option<Action> {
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
            KeyCode::Char(ch) => Some(Action::AcquireInput(ch)),
            _ => None,
        };
    }
    if app.tab == Tab::Acquire {
        return match code {
            KeyCode::Char('q') | KeyCode::Esc => Some(Action::Quit),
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
    match code {
        KeyCode::Char('q') | KeyCode::Esc => Some(Action::Quit),
        KeyCode::Tab => Some(Action::NextTab),
        KeyCode::BackTab => Some(Action::PrevTab),
        KeyCode::Char('j') | KeyCode::Down => Some(Action::MoveDown),
        KeyCode::Char('k') | KeyCode::Up => Some(Action::MoveUp),
        KeyCode::Char('/') => Some(Action::StartSearch),
        KeyCode::Char('a') => Some(Action::OpenAcquire),
        _ => None,
    }
}
