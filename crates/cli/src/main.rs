use clap::{Parser, Subcommand};
use fiches_core::{
    BaseSnapshot, DoctorReport, Entry, FsStore, LibraryStore, ProjectId, ProjectLink, SyncAction,
    SyncPlan, apply_sync, parse_bib, plan_sync, run_doctor,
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
}

#[derive(Parser)]
#[command(name = "fiches", version, about = "Personal bibliographic manager")]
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
        Command::Doctor { json } => run_doctor_cmd(&store, json),
    }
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
