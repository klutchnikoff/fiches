use bibsource::{Client as SourceClient, ClientConfig, Provider, Search};
use clap::{Parser, Subcommand, ValueEnum};
use fiches_acquire::to_core_metadata;
use fiches_core::{
    AttachmentRole, BaseSnapshot, DoctorReport, Entry, EntryId, FsStore, LibraryStore, ProjectId,
    ProjectLink, SyncAction, SyncPlan, apply_sync, attach_pdf, create_note, find_matches,
    parse_bib, plan_sync, resolve_asset_path, run_doctor,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;
use thiserror::Error;

#[derive(Debug, Error)]
enum CliError {
    #[error(transparent)]
    Core(#[from] fiches_core::CoreError),
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not determine default library directory; pass --library")]
    MissingHome,
    #[error("project not found: {0}")]
    ProjectNotFound(String),
    #[error("ambiguous project name '{0}'; pass the project ID instead")]
    AmbiguousProject(String),
    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("bibliographic acquisition error: {0}")]
    Source(#[from] bibsource::Error),
    /// Invalid entry identifier.
    #[error("invalid entry ID: {0}")]
    InvalidEntryId(String),
    #[error("async runtime error: {0}")]
    Runtime(std::io::Error),
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum RoleArg {
    Published,
    Preprint,
    Supplement,
    Other,
}

impl From<RoleArg> for AttachmentRole {
    fn from(value: RoleArg) -> Self {
        match value {
            RoleArg::Published => Self::Published,
            RoleArg::Preprint => Self::Preprint,
            RoleArg::Supplement => Self::Supplement,
            RoleArg::Other => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum SourceArg {
    All,
    Doi,
    Zbmath,
    Cairn,
    Crossref,
}

impl SourceArg {
    fn providers(self) -> Vec<Provider> {
        match self {
            Self::All => vec![Provider::Zbmath, Provider::Cairn, Provider::Crossref],
            Self::Doi => vec![Provider::Doi],
            Self::Zbmath => vec![Provider::Zbmath],
            Self::Cairn => vec![Provider::Cairn],
            Self::Crossref => vec![Provider::Crossref],
        }
    }
}

#[derive(Parser)]
#[command(name = "fiches-cli", version, about = "Personal bibliographic manager")]
struct Cli {
    /// Path to the personal fiches library directory.
    #[arg(long, env = "FICHES_LIBRARY", global = true)]
    library: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Link a project `.bib` file inside the personal library (leaves the project untouched).
    Link {
        /// Path to the project's `.bib` file.
        bib_path: PathBuf,
        /// Human-readable project name (defaults to the parent directory name).
        #[arg(long)]
        name: Option<String>,
        /// Import all entries currently in the `.bib` file into the library as the initial sync base.
        #[arg(long)]
        import: bool,
        /// Output the created project link as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Update the `.bib` path of a moved project while preserving all mappings and snapshots.
    Relink {
        /// New path to the project's `.bib` file.
        new_bib_path: PathBuf,
        /// Project ID or unique name.
        #[arg(long)]
        project: String,
    },
    /// List linked projects.
    Projects {
        /// Output projects as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Compute (and optionally apply) a three-way sync plan for a linked project.
    Sync {
        /// Project ID or unique name.
        #[arg(long)]
        project: String,
        /// Apply the sync plan atomically (refused if any conflict exists).
        #[arg(long)]
        apply: bool,
        /// Output the sync plan as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Search or resolve a reference online via bibsource (with duplicate detection).
    Fetch {
        /// DOI, Cairn identifier/URL, or free-text bibliographic query.
        query: String,
        /// Source(s) to query.
        #[arg(long, value_enum, default_value_t = SourceArg::All)]
        source: SourceArg,
        /// Maximum number of candidates to request (1-20).
        #[arg(long, default_value_t = 5)]
        limit: usize,
        /// Optional contact email for Crossref's polite pool.
        #[arg(long, env = "BIBSOURCE_MAILTO")]
        mailto: Option<String>,
        /// Add the reference to the library if a single non-duplicate candidate is returned.
        #[arg(long)]
        add: bool,
        /// Output results as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Copy a PDF into the library (`pdfs/`) and attach it to an entry.
    Attach {
        /// Entry ID (UUID).
        entry_id: String,
        /// Path to the PDF file to copy into the library.
        pdf_path: PathBuf,
        /// Attachment role.
        #[arg(long, value_enum, default_value_t = RoleArg::Published)]
        role: RoleArg,
        /// Output the attachment metadata as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Create and link a Markdown note inside the library (`notes/`).
    Note {
        /// Entry ID (UUID).
        entry_id: String,
        /// Optional human-readable label for this note.
        #[arg(long)]
        label: Option<String>,
        /// Output the note link metadata as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Check library health: missing project `.bib` files, PDFs, notes, and dangling mappings.
    Doctor {
        /// Output the report as JSON.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, CliError> {
    let library_dir = match cli.library {
        Some(path) => path,
        None => home::home_dir()
            .map(|h| h.join("fiches-library"))
            .ok_or(CliError::MissingHome)?,
    };
    let store = FsStore::open(library_dir)?;

    match cli.command {
        Command::Link {
            bib_path,
            name,
            import,
            json,
        } => run_link(&store, bib_path, name, import, json),
        Command::Relink {
            new_bib_path,
            project,
        } => run_relink(&store, new_bib_path, &project),
        Command::Projects { json } => run_projects(&store, json),
        Command::Sync {
            project,
            apply,
            json,
        } => run_sync(&store, &project, apply, json),
        Command::Fetch {
            query,
            source,
            limit,
            mailto,
            add,
            json,
        } => run_fetch(&store, query, source, limit, mailto, add, json),
        Command::Attach {
            entry_id,
            pdf_path,
            role,
            json,
        } => run_attach(&store, &entry_id, &pdf_path, role.into(), json),
        Command::Note {
            entry_id,
            label,
            json,
        } => run_note(&store, &entry_id, label, json),
        Command::Doctor { json } => run_doctor_cmd(&store, json),
    }
}

fn run_attach(
    store: &FsStore,
    entry_id: &str,
    pdf_path: &Path,
    role: AttachmentRole,
    json: bool,
) -> Result<ExitCode, CliError> {
    let id =
        EntryId::from_str(entry_id).map_err(|_| CliError::InvalidEntryId(entry_id.to_string()))?;
    let attachment = attach_pdf(store, id, pdf_path, role)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&attachment)?);
    } else {
        println!("{}", resolve_asset_path(store, &attachment.path).display());
    }
    Ok(ExitCode::SUCCESS)
}

fn run_note(
    store: &FsStore,
    entry_id: &str,
    label: Option<String>,
    json: bool,
) -> Result<ExitCode, CliError> {
    let id =
        EntryId::from_str(entry_id).map_err(|_| CliError::InvalidEntryId(entry_id.to_string()))?;
    let note = create_note(store, id, label)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&note)?);
    } else {
        println!("{}", resolve_asset_path(store, &note.path).display());
    }
    Ok(ExitCode::SUCCESS)
}

fn run_link(
    store: &FsStore,
    bib_path: PathBuf,
    name: Option<String>,
    import: bool,
    json: bool,
) -> Result<ExitCode, CliError> {
    let bib_path = resolve_path(&bib_path);
    let name = name.unwrap_or_else(|| infer_project_name(&bib_path));
    let mut project = ProjectLink::new(name, bib_path.clone());
    if import {
        let source = read_text(&bib_path)?;
        let records = parse_bib(&source)?;
        for record in records {
            let entry = Entry::new(record.metadata.clone());
            store.save_entry(&entry)?;
            project.link_entry(
                record.citekey,
                entry.id,
                Some(BaseSnapshot {
                    metadata: record.metadata,
                }),
            )?;
        }
    }
    store.save_project(&project)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&project)?);
    } else {
        println!(
            "linked project {} ({}) -> {} ({} mappings)",
            project.name,
            project.id,
            project.bib_path.display(),
            project.mappings.len()
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn run_relink(
    store: &FsStore,
    new_bib_path: PathBuf,
    project_ref: &str,
) -> Result<ExitCode, CliError> {
    let id = resolve_project_id(store, project_ref)?;
    let updated = store.relink_project(id, resolve_path(&new_bib_path))?;
    println!(
        "relinked project {} ({}) -> {}",
        updated.name,
        updated.id,
        updated.bib_path.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn run_projects(store: &FsStore, json: bool) -> Result<ExitCode, CliError> {
    let projects = store.list_projects()?;
    if json {
        println!("{}", serde_json::to_string_pretty(&projects)?);
    } else if projects.is_empty() {
        println!("no linked projects");
    } else {
        for p in projects {
            let status = if p.bib_path.exists() { "ok" } else { "missing" };
            println!(
                "{}  {}  [{}]  {}  ({} mappings)",
                p.id,
                p.name,
                status,
                p.bib_path.display(),
                p.mappings.len()
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn run_sync(
    store: &FsStore,
    project_ref: &str,
    apply: bool,
    json: bool,
) -> Result<ExitCode, CliError> {
    let id = resolve_project_id(store, project_ref)?;
    let mut project = store.load_project(id)?;
    let source = read_text(&project.bib_path)?;
    let bib_records = parse_bib(&source)?;
    let entries = store.list_entries()?;
    let plan = plan_sync(&project, &entries, &bib_records);

    if apply && !plan.has_conflicts() {
        let applied = apply_sync(store, &mut project, &source, &plan)?;
        if json {
            let payload = serde_json::json!({
                "plan": plan,
                "applied": applied,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        } else {
            print_sync_plan(&plan, true);
            println!(
                "applied: {} library updated, {} project updated, {} base snapshot(s) updated",
                applied.library_updated, applied.project_updated, applied.bases_updated
            );
        }
        return Ok(ExitCode::SUCCESS);
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&plan)?);
    } else {
        print_sync_plan(&plan, false);
        if apply && plan.has_conflicts() {
            eprintln!("refusing to apply sync plan due to unresolved conflicts");
        }
    }

    if plan.has_conflicts() {
        Ok(ExitCode::from(2))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn run_fetch(
    store: &FsStore,
    query: String,
    source: SourceArg,
    limit: usize,
    mailto: Option<String>,
    add: bool,
    json: bool,
) -> Result<ExitCode, CliError> {
    let config = ClientConfig {
        mailto: mailto.filter(|m| !m.trim().is_empty()),
        ..ClientConfig::default()
    };
    let client = SourceClient::with_config(config)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(CliError::Runtime)?;
    let results = runtime.block_on(client.search(Search {
        query,
        sources: source.providers(),
        limit,
    }));

    let library_entries = store.list_entries()?;
    let mut items = Vec::with_capacity(results.candidates.len());
    for candidate in &results.candidates {
        let metadata = to_core_metadata(&candidate.metadata);
        let duplicates = find_matches(&metadata, &library_entries);
        items.push((candidate, metadata, duplicates));
    }

    let mut added_entry: Option<Entry> = None;
    let mut refused = false;
    if add {
        if items.len() == 1 && items[0].2.is_empty() {
            let entry = Entry::new(items[0].1.clone());
            store.save_entry(&entry)?;
            added_entry = Some(entry);
        } else {
            refused = true;
        }
    }

    if json {
        let json_candidates: Vec<_> = items
            .iter()
            .map(|(candidate, metadata, duplicates)| {
                serde_json::json!({
                    "provider": candidate.provider,
                    "source_url": candidate.source_url,
                    "metadata": metadata,
                    "warnings": candidate.warnings,
                    "duplicates": duplicates,
                })
            })
            .collect();
        let payload = serde_json::json!({
            "candidates": json_candidates,
            "issues": results.issues,
            "added": added_entry,
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
    } else {
        for (idx, (candidate, metadata, duplicates)) in items.iter().enumerate() {
            let title = metadata.title.as_deref().unwrap_or("(untitled)");
            let year = metadata
                .date
                .map(|d| format!(" ({})", d.year))
                .unwrap_or_default();
            println!(
                "{}. [{}] {title}{year}",
                idx + 1,
                candidate.provider.label()
            );
            if let Some(doi) = &metadata.identifiers.doi {
                println!("   doi: {doi}");
            }
            for dup in duplicates {
                println!(
                    "   possible duplicate: {} ({:?})",
                    dup.entry_id, dup.strength
                );
            }
        }
        for issue in &results.issues {
            eprintln!("warning: {issue}");
        }
        if let Some(entry) = &added_entry {
            println!("added entry {}", entry.id);
        } else if refused {
            if items.is_empty() {
                eprintln!("refusing to add: no candidates found");
            } else if items.len() > 1 {
                eprintln!(
                    "refusing to add: {} candidates returned (narrow the query or add interactively later)",
                    items.len()
                );
            } else {
                eprintln!("refusing to add: potential duplicate(s) already in library");
            }
        }
    }

    if refused {
        Ok(ExitCode::from(2))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn run_doctor_cmd(store: &FsStore, json: bool) -> Result<ExitCode, CliError> {
    let report = run_doctor(store)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_doctor_report(&report);
    }
    if report.is_healthy() {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(1))
    }
}

fn resolve_project_id(store: &FsStore, project_ref: &str) -> Result<ProjectId, CliError> {
    if let Ok(id) = ProjectId::from_str(project_ref) {
        return Ok(id);
    }
    let matches: Vec<ProjectLink> = store
        .list_projects()?
        .into_iter()
        .filter(|p| p.name == project_ref)
        .collect();
    match matches.as_slice() {
        [] => Err(CliError::ProjectNotFound(project_ref.to_string())),
        [single] => Ok(single.id),
        _ => Err(CliError::AmbiguousProject(project_ref.to_string())),
    }
}

fn resolve_path(path: &Path) -> PathBuf {
    fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

fn infer_project_name(bib_path: &Path) -> String {
    bib_path
        .parent()
        .and_then(Path::file_name)
        .or_else(|| bib_path.file_stem())
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("project")
        .to_string()
}

fn print_sync_plan(plan: &SyncPlan, applied: bool) {
    let s = &plan.summary;
    let mode = if applied { "apply" } else { "dry-run" };
    println!(
        "sync plan ({mode}): {} unchanged, {} merged, {} pull, {} push, {} conflicts, {} new, {} missing-from-project, {} missing-from-library",
        s.unchanged,
        s.merged,
        s.pull_from_project,
        s.push_to_project,
        s.conflicts,
        s.new_in_project,
        s.missing_from_project,
        s.missing_from_library
    );
    for item in &plan.items {
        match &item.action {
            SyncAction::Unchanged { .. } => {}
            SyncAction::Merged {
                update_library,
                update_project,
                ..
            } => println!(
                "  merged   {} (library={}, project={})",
                item.citekey, update_library, update_project
            ),
            SyncAction::PullFromProject { .. } => println!("  pull     {}", item.citekey),
            SyncAction::PushToProject { .. } => println!("  push     {}", item.citekey),
            SyncAction::Conflict { conflicts, .. } => {
                let fields: Vec<&str> = conflicts.iter().map(|c| c.field.as_str()).collect();
                println!("  conflict {} [{}]", item.citekey, fields.join(", "));
            }
            SyncAction::NewInProject {
                suggested_entry_ids,
                ..
            } => {
                if suggested_entry_ids.is_empty() {
                    println!("  new      {}", item.citekey);
                } else {
                    println!(
                        "  new      {} (possible match: {})",
                        item.citekey,
                        suggested_entry_ids
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
            }
            SyncAction::MissingFromProject { .. } => {
                println!("  missing  {} (project)", item.citekey)
            }
            SyncAction::MissingFromLibrary { .. } => {
                println!("  missing  {} (library)", item.citekey)
            }
        }
    }
}

fn print_doctor_report(report: &DoctorReport) {
    if report.is_healthy() {
        println!(
            "healthy: {} entries checked, {} projects checked",
            report.entries_checked, report.projects_checked
        );
        return;
    }
    println!(
        "{} issue(s) found ({} entries checked, {} projects checked):",
        report.issues.len(),
        report.entries_checked,
        report.projects_checked
    );
    for issue in &report.issues {
        println!("  - {:?}", issue.kind);
    }
}

fn read_text(path: &Path) -> Result<String, CliError> {
    fs::read_to_string(path).map_err(|source| CliError::ReadFile {
        path: path.to_path_buf(),
        source,
    })
}
