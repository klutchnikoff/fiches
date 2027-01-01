use crate::error::{CoreError, Result};
use crate::id::{EntryId, ProjectId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryType {
    Article,
    Chapter,
    Book,
    Proceedings,
    Periodical,
    Thesis,
    Report,
    Web,
    Repository,
    Misc,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    /// Family name, or the full literal name for corporate/institutional authors.
    pub family: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given: Option<String>,
}

impl Person {
    pub fn new(family: impl Into<String>, given: Option<String>) -> Option<Self> {
        let family = family.into().trim().to_string();
        if family.is_empty() {
            return None;
        }
        let given = given
            .map(|g| g.trim().to_string())
            .filter(|g| !g.is_empty());
        Some(Self { family, given })
    }

    pub fn display_name(&self) -> String {
        match &self.given {
            Some(given) => format!("{given} {}", self.family),
            None => self.family.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PartialDate {
    pub year: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<u8>,
}

impl PartialDate {
    pub fn new(year: i32, month: Option<u8>, day: Option<u8>) -> Self {
        let month = month.filter(|m| (1..=12).contains(m));
        let day = day
            .filter(|_| month.is_some())
            .filter(|d| (1..=31).contains(d));
        Self { year, month, day }
    }
}

impl fmt::Display for PartialDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}", self.year)?;
        if let Some(month) = self.month {
            write!(f, "-{month:02}")?;
            if let Some(day) = self.day {
                write!(f, "-{day:02}")?;
            }
        }
        Ok(())
    }
}

/// External bibliographic identifiers used for deduplication and matching,
/// never as the internal primary key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identifiers {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isbn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arxiv: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zbmath: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cairn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hal: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Publisher {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Container {
    pub entry_type: EntryType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<PartialDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<Publisher>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub editors: Vec<Person>,
    #[serde(default)]
    pub identifiers: Identifiers,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadata {
    pub entry_type: EntryType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<Person>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub editors: Vec<Person>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<PartialDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container: Option<Container>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<Publisher>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_range: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default)]
    pub identifiers: Identifiers,
}

impl Metadata {
    pub fn new(entry_type: EntryType) -> Self {
        Self {
            entry_type,
            title: None,
            authors: Vec::new(),
            editors: Vec::new(),
            date: None,
            container: None,
            publisher: None,
            page_range: None,
            volume: None,
            issue: None,
            edition: None,
            version: None,
            language: None,
            url: None,
            identifiers: Identifiers::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentRole {
    Published,
    Preprint,
    Supplement,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    pub path: PathBuf,
    pub role: AttachmentRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteLink {
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Canonical bibliographic record stored in the personal library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: EntryId,
    /// Optional preferred key in the personal library; project `.bib` files
    /// always keep their own local `citekey`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_key: Option<String>,
    pub metadata: Metadata,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<NoteLink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

impl Entry {
    pub fn new(metadata: Metadata) -> Self {
        Self {
            id: EntryId::generate(),
            suggested_key: None,
            metadata,
            attachments: Vec::new(),
            notes: Vec::new(),
            tags: Vec::new(),
        }
    }
}

/// Reference state recorded at the last successful three-way sync for a
/// linked project entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseSnapshot {
    pub metadata: Metadata,
}

/// Association between a project-local `citekey` and an [`EntryId`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectEntryLink {
    pub entry_id: EntryId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<BaseSnapshot>,
}

/// Metadata stored *only* inside the personal library to track a project `.bib`
/// file without adding files or comments inside the project repository.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectLink {
    pub id: ProjectId,
    pub name: String,
    pub bib_path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_remote: Option<String>,
    /// Mapping from project-local `citekey` to personal library entry and sync base.
    #[serde(default)]
    pub mappings: BTreeMap<String, ProjectEntryLink>,
}

impl ProjectLink {
    pub fn new(name: impl Into<String>, bib_path: PathBuf) -> Self {
        Self {
            id: ProjectId::generate(),
            name: name.into(),
            bib_path,
            git_remote: None,
            mappings: BTreeMap::new(),
        }
    }

    pub fn link_entry(
        &mut self,
        citekey: impl Into<String>,
        entry_id: EntryId,
        base: Option<BaseSnapshot>,
    ) -> Result<()> {
        let citekey = citekey.into().trim().to_string();
        if citekey.is_empty() || citekey.chars().any(char::is_whitespace) {
            return Err(CoreError::InvalidCitekey(citekey));
        }
        if let Some(existing) = self.mappings.get(&citekey)
            && existing.entry_id != entry_id
        {
            return Err(CoreError::DuplicateCitekey {
                project_id: self.id,
                citekey,
            });
        }
        self.mappings
            .insert(citekey, ProjectEntryLink { entry_id, base });
        Ok(())
    }

    pub fn relink(&mut self, new_bib_path: PathBuf) {
        self.bib_path = new_bib_path;
    }
}
