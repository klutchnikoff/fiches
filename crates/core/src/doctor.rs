use crate::duplicates::{MatchReason, MatchStrength, find_library_duplicates};
use crate::error::Result;
use crate::id::{EntryId, ProjectId};
use crate::store::LibraryStore;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoctorIssueKind {
    MissingProjectBib {
        project_id: ProjectId,
        project_name: String,
        bib_path: PathBuf,
    },
    DanglingProjectMapping {
        project_id: ProjectId,
        project_name: String,
        citekey: String,
        entry_id: EntryId,
    },
    MissingAttachment {
        entry_id: EntryId,
        path: PathBuf,
    },
    MissingNote {
        entry_id: EntryId,
        path: PathBuf,
    },
    PotentialDuplicate {
        first: EntryId,
        second: EntryId,
        strength: MatchStrength,
        reasons: Vec<MatchReason>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorIssue {
    pub kind: DoctorIssueKind,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorReport {
    pub entries_checked: usize,
    pub projects_checked: usize,
    pub issues: Vec<DoctorIssue>,
}

impl DoctorReport {
    pub fn is_healthy(&self) -> bool {
        self.issues.is_empty()
    }
}

/// Inspect the library for broken project links, dangling citekey mappings,
/// missing PDF attachments, and missing Markdown notes.
pub fn run_doctor(store: &dyn LibraryStore) -> Result<DoctorReport> {
    let entries = store.list_entries()?;
    let projects = store.list_projects()?;
    let entry_ids: BTreeSet<EntryId> = entries.iter().map(|e| e.id).collect();
    let mut issues = Vec::new();

    for project in &projects {
        if !project.bib_path.exists() {
            issues.push(DoctorIssue {
                kind: DoctorIssueKind::MissingProjectBib {
                    project_id: project.id,
                    project_name: project.name.clone(),
                    bib_path: project.bib_path.clone(),
                },
            });
        }
        for (citekey, link) in &project.mappings {
            if !entry_ids.contains(&link.entry_id) {
                issues.push(DoctorIssue {
                    kind: DoctorIssueKind::DanglingProjectMapping {
                        project_id: project.id,
                        project_name: project.name.clone(),
                        citekey: citekey.clone(),
                        entry_id: link.entry_id,
                    },
                });
            }
        }
    }

    for entry in &entries {
        for attachment in &entry.attachments {
            let resolved = resolve_path(store, &attachment.path);
            if !resolved.exists() {
                issues.push(DoctorIssue {
                    kind: DoctorIssueKind::MissingAttachment {
                        entry_id: entry.id,
                        path: attachment.path.clone(),
                    },
                });
            }
        }
        for note in &entry.notes {
            let resolved = resolve_path(store, &note.path);
            if !resolved.exists() {
                issues.push(DoctorIssue {
                    kind: DoctorIssueKind::MissingNote {
                        entry_id: entry.id,
                        path: note.path.clone(),
                    },
                });
            }
        }
    }

    for pair in find_library_duplicates(&entries) {
        issues.push(DoctorIssue {
            kind: DoctorIssueKind::PotentialDuplicate {
                first: pair.first,
                second: pair.second,
                strength: pair.strength,
                reasons: pair.reasons,
            },
        });
    }

    Ok(DoctorReport {
        entries_checked: entries.len(),
        projects_checked: projects.len(),
        issues,
    })
}

fn resolve_path(store: &dyn LibraryStore, path: &std::path::Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    match store.root() {
        Some(root) => root.join(path),
        None => path.to_path_buf(),
    }
}
