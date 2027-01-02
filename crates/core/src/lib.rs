//! Pure, synchronous domain layer for `fiches`.
//!
//! No UI, localization (`fluent`), async runtime (`tokio`), or transport
//! dependencies belong in this crate.

pub mod apply;
pub mod assets;
pub mod bib;
pub mod doctor;
pub mod duplicates;
pub mod error;
pub mod id;
pub mod model;
pub mod store;
pub mod sync;

pub use apply::{
    ApplyResult, EntryResolution, ResolutionStrategy, apply_decisions, apply_sync, resolve_entry,
};
pub use assets::{attach_pdf, create_note, entry_slug, resolve_asset_path};
pub use bib::{BibRecord, format_bib_entry, parse_bib, replace_bib_entries};
pub use doctor::{DoctorIssue, DoctorIssueKind, DoctorReport, run_doctor};
pub use duplicates::{
    DuplicateMatch, DuplicatePair, MatchReason, MatchStrength, find_library_duplicates,
    find_matches,
};
pub use error::{CoreError, Result};
pub use id::{EntryId, ProjectId};
pub use model::{
    Attachment, AttachmentRole, BaseSnapshot, Container, Entry, EntryType, Identifiers, Metadata,
    MetadataField, NoteLink, PartialDate, Person, ProjectEntryLink, ProjectLink, Publisher,
};
pub use store::{FsStore, LibraryStore};
pub use sync::{FieldConflict, SyncAction, SyncItem, SyncPlan, SyncSummary, plan_sync};

#[cfg(test)]
mod apply_tests;
#[cfg(test)]
mod duplicates_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod tests;
