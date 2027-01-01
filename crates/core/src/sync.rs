use crate::bib::BibRecord;
use crate::id::EntryId;
use crate::model::{
    Container, Entry, EntryType, Identifiers, Metadata, PartialDate, Person, ProjectLink, Publisher,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Field-level conflict discovered during a three-way merge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldConflict {
    pub field: String,
    pub base: Value,
    pub library: Value,
    pub project: Value,
}

/// Action planned for a single project-local `citekey`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SyncAction {
    /// No effective change on either side.
    Unchanged { entry_id: EntryId },
    /// Both sides modified the same fields to the same values, or edited
    /// disjoint fields cleanly.
    Merged {
        entry_id: EntryId,
        merged: Metadata,
        update_library: bool,
        update_project: bool,
    },
    /// Project changed relative to base; library did not.
    PullFromProject {
        entry_id: EntryId,
        metadata: Metadata,
    },
    /// Library changed relative to base; project did not.
    PushToProject {
        entry_id: EntryId,
        metadata: Metadata,
    },
    /// Both sides changed the same field(s) differently; never auto-resolved.
    Conflict {
        entry_id: EntryId,
        conflicts: Vec<FieldConflict>,
    },
    /// Present in the project `.bib` without a mapping in the project link.
    NewInProject {
        metadata: Metadata,
        /// Existing library entries sharing a strong identifier (e.g. DOI),
        /// surfaced for explicit user confirmation rather than silent linking.
        suggested_entry_ids: Vec<EntryId>,
    },
    /// Mapped in the project link, but absent from the current project `.bib`.
    MissingFromProject { entry_id: EntryId },
    /// Mapped to an `EntryId` that no longer exists in the personal library.
    MissingFromLibrary { entry_id: EntryId },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncItem {
    pub citekey: String,
    #[serde(flatten)]
    pub action: SyncAction,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncSummary {
    pub unchanged: usize,
    pub merged: usize,
    pub pull_from_project: usize,
    pub push_to_project: usize,
    pub conflicts: usize,
    pub new_in_project: usize,
    pub missing_from_project: usize,
    pub missing_from_library: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPlan {
    pub items: Vec<SyncItem>,
    pub summary: SyncSummary,
}

impl SyncPlan {
    pub fn has_conflicts(&self) -> bool {
        self.summary.conflicts > 0
    }
}

/// Compute a pure, side-effect-free three-way sync plan between the personal
/// library and a project's parsed `.bib` entries.
pub fn plan_sync(
    project: &ProjectLink,
    library_entries: &[Entry],
    bib_records: &[BibRecord],
) -> SyncPlan {
    let entries_by_id: BTreeMap<EntryId, &Entry> =
        library_entries.iter().map(|e| (e.id, e)).collect();
    let bib_by_key: BTreeMap<&str, &BibRecord> = bib_records
        .iter()
        .map(|r| (r.citekey.as_str(), r))
        .collect();

    let mut all_keys: BTreeSet<&str> = BTreeSet::new();
    all_keys.extend(project.mappings.keys().map(String::as_str));
    all_keys.extend(bib_by_key.keys().copied());

    let mut items = Vec::with_capacity(all_keys.len());
    let mut summary = SyncSummary::default();

    for key in all_keys {
        let action = match (project.mappings.get(key), bib_by_key.get(key).copied()) {
            (Some(link), Some(bib)) => match entries_by_id.get(&link.entry_id) {
                Some(entry) => {
                    let base = link.base.as_ref().map(|b| &b.metadata);
                    merge_three_way(link.entry_id, base, &entry.metadata, &bib.metadata)
                }
                None => SyncAction::MissingFromLibrary {
                    entry_id: link.entry_id,
                },
            },
            (Some(link), None) => SyncAction::MissingFromProject {
                entry_id: link.entry_id,
            },
            (None, Some(bib)) => {
                let suggested_entry_ids = find_identifier_matches(library_entries, &bib.metadata);
                SyncAction::NewInProject {
                    metadata: bib.metadata.clone(),
                    suggested_entry_ids,
                }
            }
            (None, None) => continue,
        };
        record_summary(&mut summary, &action);
        items.push(SyncItem {
            citekey: key.to_string(),
            action,
        });
    }

    SyncPlan { items, summary }
}

fn record_summary(summary: &mut SyncSummary, action: &SyncAction) {
    match action {
        SyncAction::Unchanged { .. } => summary.unchanged += 1,
        SyncAction::Merged { .. } => summary.merged += 1,
        SyncAction::PullFromProject { .. } => summary.pull_from_project += 1,
        SyncAction::PushToProject { .. } => summary.push_to_project += 1,
        SyncAction::Conflict { .. } => summary.conflicts += 1,
        SyncAction::NewInProject { .. } => summary.new_in_project += 1,
        SyncAction::MissingFromProject { .. } => summary.missing_from_project += 1,
        SyncAction::MissingFromLibrary { .. } => summary.missing_from_library += 1,
    }
}

fn merge_three_way(
    entry_id: EntryId,
    base: Option<&Metadata>,
    library: &Metadata,
    project: &Metadata,
) -> SyncAction {
    if library == project {
        return SyncAction::Unchanged { entry_id };
    }

    let Some(base) = base else {
        // Without a base snapshot, any divergence is reported explicitly.
        let mut conflicts = Vec::new();
        collect_diff_without_base(library, project, &mut conflicts);
        return SyncAction::Conflict {
            entry_id,
            conflicts,
        };
    };

    if library == base {
        return SyncAction::PullFromProject {
            entry_id,
            metadata: project.clone(),
        };
    }
    if project == base {
        return SyncAction::PushToProject {
            entry_id,
            metadata: library.clone(),
        };
    }

    let mut conflicts = Vec::new();
    let mut update_library = false;
    let mut update_project = false;

    macro_rules! merge_field {
        ($field:ident) => {{
            let b = &base.$field;
            let l = &library.$field;
            let p = &project.$field;
            if l == p {
                l.clone()
            } else if l == b {
                update_library = true;
                p.clone()
            } else if p == b {
                update_project = true;
                l.clone()
            } else {
                conflicts.push(FieldConflict {
                    field: stringify!($field).to_string(),
                    base: json_val(b),
                    library: json_val(l),
                    project: json_val(p),
                });
                l.clone()
            }
        }};
    }

    let entry_type: EntryType = merge_field!(entry_type);
    let title: Option<String> = merge_field!(title);
    let authors: Vec<Person> = merge_field!(authors);
    let editors: Vec<Person> = merge_field!(editors);
    let date: Option<PartialDate> = merge_field!(date);
    let container: Option<Container> = merge_field!(container);
    let publisher: Option<Publisher> = merge_field!(publisher);
    let page_range: Option<String> = merge_field!(page_range);
    let volume: Option<String> = merge_field!(volume);
    let issue: Option<String> = merge_field!(issue);
    let edition: Option<String> = merge_field!(edition);
    let version: Option<String> = merge_field!(version);
    let language: Option<String> = merge_field!(language);
    let url: Option<String> = merge_field!(url);
    let identifiers: Identifiers = merge_field!(identifiers);

    if !conflicts.is_empty() {
        return SyncAction::Conflict {
            entry_id,
            conflicts,
        };
    }

    SyncAction::Merged {
        entry_id,
        merged: Metadata {
            entry_type,
            title,
            authors,
            editors,
            date,
            container,
            publisher,
            page_range,
            volume,
            issue,
            edition,
            version,
            language,
            url,
            identifiers,
        },
        update_library,
        update_project,
    }
}

fn collect_diff_without_base(
    library: &Metadata,
    project: &Metadata,
    conflicts: &mut Vec<FieldConflict>,
) {
    macro_rules! check_field {
        ($field:ident) => {
            if library.$field != project.$field {
                conflicts.push(FieldConflict {
                    field: stringify!($field).to_string(),
                    base: Value::Null,
                    library: json_val(&library.$field),
                    project: json_val(&project.$field),
                });
            }
        };
    }
    check_field!(entry_type);
    check_field!(title);
    check_field!(authors);
    check_field!(editors);
    check_field!(date);
    check_field!(container);
    check_field!(publisher);
    check_field!(page_range);
    check_field!(volume);
    check_field!(issue);
    check_field!(edition);
    check_field!(version);
    check_field!(language);
    check_field!(url);
    check_field!(identifiers);
}

fn json_val<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

fn find_identifier_matches(library_entries: &[Entry], metadata: &Metadata) -> Vec<EntryId> {
    let doi = metadata
        .identifiers
        .doi
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());
    let Some(doi) = doi else {
        return Vec::new();
    };
    library_entries
        .iter()
        .filter(|e| {
            e.metadata
                .identifiers
                .doi
                .as_deref()
                .is_some_and(|d| d.trim().eq_ignore_ascii_case(&doi))
        })
        .map(|e| e.id)
        .collect()
}
