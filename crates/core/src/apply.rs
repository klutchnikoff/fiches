use crate::bib::{parse_bib, replace_bib_entries};
use crate::error::{CoreError, Result};
use crate::id::EntryId;
use crate::model::{BaseSnapshot, Metadata, ProjectLink};
use crate::store::LibraryStore;
use crate::sync::{SyncAction, SyncPlan};
use atomic_write_file::AtomicWriteFile;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// Explicit per-entry resolution chosen during interactive staging.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryResolution {
    KeepLibrary,
    TakeProject,
    Merged(Box<Metadata>),
    Ignore,
}

/// Apply a staged batch of per-entry resolutions atomically to the personal
/// library, the project `.bib` file (preserving comments and untouched entries),
/// and the project's `BaseSnapshot` map.
pub fn apply_decisions(
    store: &dyn LibraryStore,
    project: &mut ProjectLink,
    bib_source: &str,
    plan: &SyncPlan,
    decisions: &BTreeMap<String, EntryResolution>,
) -> Result<ApplyResult> {
    let bib_by_key: BTreeMap<String, Metadata> = parse_bib(bib_source)?
        .into_iter()
        .map(|r| (r.citekey, r.metadata))
        .collect();

    let mut bib_updates: BTreeMap<String, Metadata> = BTreeMap::new();
    let mut library_updates: Vec<(EntryId, Metadata)> = Vec::new();
    let mut base_updates: Vec<(String, EntryId, Metadata)> = Vec::new();

    for item in &plan.items {
        let Some(decision) = decisions.get(&item.citekey) else {
            continue;
        };
        let entry_id = match &item.action {
            SyncAction::PullFromProject { entry_id, .. }
            | SyncAction::PushToProject { entry_id, .. }
            | SyncAction::Merged { entry_id, .. }
            | SyncAction::Conflict { entry_id, .. } => *entry_id,
            _ => continue,
        };
        match decision {
            EntryResolution::Ignore => {}
            EntryResolution::KeepLibrary => {
                let entry = store.load_entry(entry_id)?;
                bib_updates.insert(item.citekey.clone(), entry.metadata.clone());
                base_updates.push((item.citekey.clone(), entry_id, entry.metadata));
            }
            EntryResolution::TakeProject => {
                if let Some(proj_meta) = bib_by_key.get(&item.citekey) {
                    library_updates.push((entry_id, proj_meta.clone()));
                    base_updates.push((item.citekey.clone(), entry_id, proj_meta.clone()));
                }
            }
            EntryResolution::Merged(merged) => {
                library_updates.push((entry_id, (**merged).clone()));
                bib_updates.insert(item.citekey.clone(), (**merged).clone());
                base_updates.push((item.citekey.clone(), entry_id, (**merged).clone()));
            }
        }
    }

    let mut result = ApplyResult {
        library_updated: library_updates.len(),
        project_updated: bib_updates.len(),
        bases_updated: base_updates.len(),
        bib_rewritten: false,
    };

    if !bib_updates.is_empty() {
        let updated_bib = replace_bib_entries(bib_source, &bib_updates)?;
        write_text_atomic(&project.bib_path, &updated_bib)?;
        result.bib_rewritten = true;
    }
    for (entry_id, metadata) in library_updates {
        let mut entry = store.load_entry(entry_id)?;
        entry.metadata = metadata;
        store.save_entry(&entry)?;
    }
    if !base_updates.is_empty() {
        for (citekey, entry_id, metadata) in base_updates {
            project.link_entry(citekey, entry_id, Some(BaseSnapshot { metadata }))?;
        }
        store.save_project(project)?;
    }

    Ok(result)
}

/// Explicit user choice when resolving a single entry between the personal
/// library (master) and a project `.bib` file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionStrategy {
    /// Keep the personal library entry and push it into the project `.bib`.
    KeepLibrary,
    /// Accept the project `.bib` entry and update the personal library entry.
    TakeProject,
}

/// Apply an explicit per-entry resolution atomically and advance the base snapshot.
pub fn resolve_entry(
    store: &dyn LibraryStore,
    project: &mut ProjectLink,
    bib_source: &str,
    citekey: &str,
    entry_id: EntryId,
    project_metadata: &Metadata,
    strategy: ResolutionStrategy,
) -> Result<()> {
    let chosen = match strategy {
        ResolutionStrategy::KeepLibrary => {
            let entry = store.load_entry(entry_id)?;
            let mut updates = BTreeMap::new();
            updates.insert(citekey.to_string(), entry.metadata.clone());
            let updated_bib = replace_bib_entries(bib_source, &updates)?;
            write_text_atomic(&project.bib_path, &updated_bib)?;
            entry.metadata
        }
        ResolutionStrategy::TakeProject => {
            let mut entry = store.load_entry(entry_id)?;
            entry.metadata = project_metadata.clone();
            store.save_entry(&entry)?;
            project_metadata.clone()
        }
    };
    project.link_entry(
        citekey.to_string(),
        entry_id,
        Some(BaseSnapshot { metadata: chosen }),
    )?;
    store.save_project(project)
}

/// Summary of mutations actually written by [`apply_sync`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyResult {
    pub library_updated: usize,
    pub project_updated: usize,
    pub bases_updated: usize,
    pub bib_rewritten: bool,
}

/// Atomically apply a conflict-free [`SyncPlan`] to the library store, the
/// project's `.bib` file (preserving untouched entries and comments), and the
/// project's `BaseSnapshot` map.
///
/// Refuses to write anything if the plan contains unresolved conflicts.
pub fn apply_sync(
    store: &dyn LibraryStore,
    project: &mut ProjectLink,
    bib_source: &str,
    plan: &SyncPlan,
) -> Result<ApplyResult> {
    if plan.has_conflicts() {
        return Err(CoreError::SyncConflicts(plan.summary.conflicts));
    }

    let mut bib_updates: BTreeMap<String, Metadata> = BTreeMap::new();
    let mut library_updates: Vec<(crate::id::EntryId, Metadata)> = Vec::new();
    let mut base_updates: Vec<(String, crate::id::EntryId, Metadata)> = Vec::new();

    for item in &plan.items {
        match &item.action {
            SyncAction::Unchanged { .. }
            | SyncAction::NewInProject { .. }
            | SyncAction::MissingFromProject { .. }
            | SyncAction::MissingFromLibrary { .. } => {}
            SyncAction::Conflict { .. } => {
                return Err(CoreError::SyncConflicts(plan.summary.conflicts));
            }
            SyncAction::PullFromProject { entry_id, metadata } => {
                library_updates.push((*entry_id, metadata.clone()));
                base_updates.push((item.citekey.clone(), *entry_id, metadata.clone()));
            }
            SyncAction::PushToProject { entry_id, metadata } => {
                bib_updates.insert(item.citekey.clone(), metadata.clone());
                base_updates.push((item.citekey.clone(), *entry_id, metadata.clone()));
            }
            SyncAction::Merged {
                entry_id,
                merged,
                update_library,
                update_project,
            } => {
                if *update_library {
                    library_updates.push((*entry_id, merged.clone()));
                }
                if *update_project {
                    bib_updates.insert(item.citekey.clone(), merged.clone());
                }
                base_updates.push((item.citekey.clone(), *entry_id, merged.clone()));
            }
        }
    }

    let mut result = ApplyResult {
        library_updated: library_updates.len(),
        project_updated: bib_updates.len(),
        bases_updated: base_updates.len(),
        bib_rewritten: false,
    };

    // Update the project `.bib` file atomically first if any entries changed.
    if !bib_updates.is_empty() {
        let updated_bib = replace_bib_entries(bib_source, &bib_updates)?;
        write_text_atomic(&project.bib_path, &updated_bib)?;
        result.bib_rewritten = true;
    }

    // Update changed library entries atomically.
    for (entry_id, metadata) in library_updates {
        let mut entry = store.load_entry(entry_id)?;
        entry.metadata = metadata;
        store.save_entry(&entry)?;
    }

    // Advance base snapshots for all reconciled entries and persist the project link.
    if !base_updates.is_empty() {
        for (citekey, entry_id, metadata) in base_updates {
            project.link_entry(citekey, entry_id, Some(BaseSnapshot { metadata }))?;
        }
        store.save_project(project)?;
    }

    Ok(result)
}

fn write_text_atomic(path: &Path, content: &str) -> Result<()> {
    let mut file = AtomicWriteFile::options()
        .open(path)
        .map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.write_all(content.as_bytes())
        .map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.commit().map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}
