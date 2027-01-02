use crate::error::{CoreError, Result};
use crate::id::EntryId;
use crate::model::{Attachment, AttachmentRole, Entry, NoteLink};
use crate::store::{FsStore, LibraryStore};
use atomic_write_file::AtomicWriteFile;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// Resolve a library-managed relative asset path (`pdfs/...`, `notes/...`)
/// against `store.root()`, leaving absolute external paths unchanged.
pub fn resolve_asset_path(store: &FsStore, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        store.root().join(path)
    }
}

/// Build a readable, stable filename stem for an entry's managed assets:
/// `<author_ascii><year>-<short_uuid>` (or `entry-<short_uuid>` without authors).
pub fn entry_slug(entry: &Entry) -> String {
    let short_id: String = entry.id.to_string().chars().take(8).collect();
    let author_part = entry
        .metadata
        .authors
        .first()
        .map(|p| ascii_slug(&p.family))
        .filter(|s| !s.is_empty());
    match (author_part, entry.metadata.date) {
        (Some(author), Some(date)) => format!("{author}{}-{short_id}", date.year),
        (Some(author), None) => format!("{author}-{short_id}"),
        (None, Some(date)) => format!("entry{}-{short_id}", date.year),
        (None, None) => format!("entry-{short_id}"),
    }
}

/// Copy a PDF file atomically into `<library>/pdfs/<slug>-<n>.pdf` and attach
/// it to `entry_id` using a portable relative path.
///
/// If an identical PDF (same bytes) is already attached to `entry_id`, returns
/// the existing attachment without creating a duplicate copy.
pub fn attach_pdf(
    store: &FsStore,
    entry_id: EntryId,
    source_path: &Path,
    role: AttachmentRole,
) -> Result<Attachment> {
    let bytes = fs::read(source_path).map_err(|source| CoreError::Io {
        path: source_path.to_path_buf(),
        source,
    })?;
    let mut entry = store.load_entry(entry_id)?;

    for existing in &entry.attachments {
        let existing_abs = resolve_asset_path(store, &existing.path);
        if let Ok(existing_bytes) = fs::read(&existing_abs)
            && existing_bytes == bytes
        {
            return Ok(existing.clone());
        }
    }

    let pdfs_dir = store.root().join("pdfs");
    fs::create_dir_all(&pdfs_dir).map_err(|source| CoreError::Io {
        path: pdfs_dir.clone(),
        source,
    })?;

    let slug = entry_slug(&entry);
    let mut index = 1usize;
    let rel_path = loop {
        let candidate = PathBuf::from(format!("pdfs/{slug}-{index}.pdf"));
        if !store.root().join(&candidate).exists() {
            break candidate;
        }
        index += 1;
    };

    let target_abs = store.root().join(&rel_path);
    write_bytes_atomic(&target_abs, &bytes)?;

    let attachment = Attachment {
        path: rel_path,
        role,
        sha256: None,
    };
    entry.attachments.push(attachment.clone());
    store.save_entry(&entry)?;
    Ok(attachment)
}

/// Create a Markdown note inside `<library>/notes/<slug>.md` (or
/// `<slug>-<n>.md` if the entry already has notes) with a minimal YAML
/// frontmatter, link it to `entry_id`, and return the created [`NoteLink`].
pub fn create_note(store: &FsStore, entry_id: EntryId, label: Option<String>) -> Result<NoteLink> {
    let mut entry = store.load_entry(entry_id)?;
    let notes_dir = store.root().join("notes");
    fs::create_dir_all(&notes_dir).map_err(|source| CoreError::Io {
        path: notes_dir.clone(),
        source,
    })?;

    let slug = entry_slug(&entry);
    let rel_path = if !store.root().join(format!("notes/{slug}.md")).exists() {
        PathBuf::from(format!("notes/{slug}.md"))
    } else {
        let mut index = 2usize;
        loop {
            let candidate = PathBuf::from(format!("notes/{slug}-{index}.md"));
            if !store.root().join(&candidate).exists() {
                break candidate;
            }
            index += 1;
        }
    };

    let content = render_note_template(&entry);
    write_bytes_atomic(&store.root().join(&rel_path), content.as_bytes())?;

    let note = NoteLink {
        path: rel_path,
        label,
    };
    entry.notes.push(note.clone());
    store.save_entry(&entry)?;
    Ok(note)
}

fn render_note_template(entry: &Entry) -> String {
    let m = &entry.metadata;
    let title = m.title.as_deref().unwrap_or("Untitled");
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!("id: {}\n", entry.id));
    out.push_str(&format!("title: \"{}\"\n", title.replace('"', "\\\"")));
    if !m.authors.is_empty() {
        let authors = m
            .authors
            .iter()
            .map(|p| format!("\"{}\"", p.display_name().replace('"', "\\\"")))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("authors: [{authors}]\n"));
    }
    if let Some(date) = m.date {
        out.push_str(&format!("year: {}\n", date.year));
    }
    if let Some(doi) = &m.identifiers.doi {
        out.push_str(&format!("doi: \"{doi}\"\n"));
    }
    out.push_str("---\n\n");
    out.push_str(&format!("# {title}\n\n"));
    out
}

fn ascii_slug(input: &str) -> String {
    input
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = AtomicWriteFile::options()
        .open(path)
        .map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.write_all(bytes).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    file.commit().map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::run_doctor;
    use crate::model::{EntryType, Metadata, PartialDate, Person};
    use tempfile::tempdir;

    fn sample_entry() -> Entry {
        let mut meta = Metadata::new(EntryType::Article);
        meta.title = Some("Modular elliptic curves".into());
        meta.authors = vec![Person {
            family: "Lévy".into(),
            given: Some("Paul".into()),
        }];
        meta.date = Some(PartialDate::new(1995, None, None));
        meta.identifiers.doi = Some("10.2307/2118559".into());
        Entry::new(meta)
    }

    #[test]
    fn attaches_pdf_and_creates_notes_with_portable_relative_paths() {
        let dir = tempdir().unwrap();
        let store = FsStore::open(dir.path().join("library")).unwrap();
        let entry = sample_entry();
        store.save_entry(&entry).unwrap();

        let slug = entry_slug(&entry);
        assert!(slug.starts_with("levy1995-"), "unexpected slug: {slug}");

        let src_pdf = dir.path().join("paper.pdf");
        fs::write(&src_pdf, b"%PDF-1.7 sample").unwrap();

        let first = attach_pdf(&store, entry.id, &src_pdf, AttachmentRole::Published).unwrap();
        assert_eq!(first.path, PathBuf::from(format!("pdfs/{slug}-1.pdf")));
        assert!(resolve_asset_path(&store, &first.path).exists());

        // Re-attaching the exact same bytes is a no-op and returns the existing link.
        let dup = attach_pdf(&store, entry.id, &src_pdf, AttachmentRole::Preprint).unwrap();
        assert_eq!(dup.path, first.path);

        let src_pdf2 = dir.path().join("supp.pdf");
        fs::write(&src_pdf2, b"%PDF-1.7 supplement").unwrap();
        let second = attach_pdf(&store, entry.id, &src_pdf2, AttachmentRole::Supplement).unwrap();
        assert_eq!(second.path, PathBuf::from(format!("pdfs/{slug}-2.pdf")));

        let note1 = create_note(&store, entry.id, None).unwrap();
        assert_eq!(note1.path, PathBuf::from(format!("notes/{slug}.md")));
        let text = fs::read_to_string(resolve_asset_path(&store, &note1.path)).unwrap();
        assert!(text.contains("title: \"Modular elliptic curves\""));
        assert!(text.contains("year: 1995"));

        let note2 = create_note(&store, entry.id, Some("Reading".into())).unwrap();
        assert_eq!(note2.path, PathBuf::from(format!("notes/{slug}-2.md")));

        // Doctor resolves relative paths against the library root and reports healthy.
        let report = run_doctor(&store).unwrap();
        assert!(report.is_healthy(), "issues: {:?}", report.issues);
    }
}
