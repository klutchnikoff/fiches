//! Pure, synchronous domain layer for `fiches`.
//!
//! No UI, localization (`fluent`), async runtime (`tokio`), or transport
//! dependencies belong in this crate.

pub mod doctor;
pub mod error;
pub mod id;
pub mod model;
pub mod store;

pub use doctor::{DoctorIssue, DoctorIssueKind, DoctorReport, run_doctor};
pub use error::{CoreError, Result};
pub use id::{EntryId, ProjectId};
pub use model::{
    Attachment, AttachmentRole, BaseSnapshot, Container, Entry, EntryType, Identifiers, Metadata,
    NoteLink, PartialDate, Person, ProjectEntryLink, ProjectLink, Publisher,
};
pub use store::{FsStore, LibraryStore};

#[cfg(test)]
mod tests;
