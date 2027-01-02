use crate::id::{EntryId, ProjectId};
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid identifier: {0}")]
    InvalidId(String),

    #[error("entry not found: {0}")]
    EntryNotFound(EntryId),

    #[error("project not found: {0}")]
    ProjectNotFound(ProjectId),

    #[error("invalid citekey: {0}")]
    InvalidCitekey(String),

    #[error("citekey already mapped in project {project_id}: {citekey}")]
    DuplicateCitekey {
        project_id: ProjectId,
        citekey: String,
    },

    #[error("bibtex parse error: {0}")]
    BibParse(String),

    #[error("cannot apply sync plan with {0} unresolved conflict(s)")]
    SyncConflicts(usize),

    #[error("io error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("serialization error at {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

pub type Result<T> = std::result::Result<T, CoreError>;
