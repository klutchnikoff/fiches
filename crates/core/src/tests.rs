use crate::{
    Attachment, AttachmentRole, BaseSnapshot, CoreError, DoctorIssueKind, Entry, EntryId,
    EntryType, FsStore, Identifiers, LibraryStore, Metadata, NoteLink, PartialDate, Person,
    ProjectId, ProjectLink, run_doctor,
};
use std::fs;
use std::str::FromStr;
use tempfile::tempdir;

fn sample_entry() -> Entry {
    let mut metadata = Metadata::new(EntryType::Article);
    metadata.title = Some("Modular elliptic curves and Fermat's Last Theorem".into());
    metadata.authors = vec![Person {
        family: "Wiles".into(),
        given: Some("Andrew".into()),
    }];
    metadata.date = Some(PartialDate::new(1995, None, None));
    metadata.identifiers = Identifiers {
        doi: Some("10.2307/2118559".into()),
        zbmath: Some("0823.11029".into()),
        ..Identifiers::default()
    };
    Entry::new(metadata)
}

#[test]
fn ids_round_trip_and_reject_invalid_values() {
    let entry_id = EntryId::generate();
    assert_eq!(EntryId::from_str(&entry_id.to_string()).unwrap(), entry_id);
    assert!(matches!(
        EntryId::from_str("not-a-uuid"),
        Err(CoreError::InvalidId(_))
    ));

    let project_id = ProjectId::generate();
    assert_eq!(
        ProjectId::from_str(&project_id.to_string()).unwrap(),
        project_id
    );
    assert!(matches!(
        ProjectId::from_str("123"),
        Err(CoreError::InvalidId(_))
    ));
}

#[test]
fn fs_store_persists_entries_and_projects_atomically() {
    let dir = tempdir().unwrap();
    let store = FsStore::open(dir.path().join("library")).unwrap();

    let entry = sample_entry();
    store.save_entry(&entry).unwrap();
    let loaded = store.load_entry(entry.id).unwrap();
    assert_eq!(loaded, entry);
    assert_eq!(store.list_entries().unwrap().len(), 1);

    let bib_path = dir.path().join("paper/refs.bib");
    let mut project = ProjectLink::new("Paper", bib_path.clone());
    project
        .link_entry(
            "wiles1995",
            entry.id,
            Some(BaseSnapshot {
                metadata: entry.metadata.clone(),
            }),
        )
        .unwrap();
    store.save_project(&project).unwrap();

    let loaded_project = store.load_project(project.id).unwrap();
    assert_eq!(loaded_project, project);
    assert_eq!(store.list_projects().unwrap().len(), 1);

    let new_bib = dir.path().join("archive/paper/refs.bib");
    let relinked = store.relink_project(project.id, new_bib.clone()).unwrap();
    assert_eq!(relinked.bib_path, new_bib);
    assert_eq!(relinked.mappings, project.mappings);

    store.delete_project(project.id).unwrap();
    store.delete_entry(entry.id).unwrap();
    assert!(matches!(
        store.load_entry(entry.id),
        Err(CoreError::EntryNotFound(_))
    ));
    assert!(matches!(
        store.load_project(project.id),
        Err(CoreError::ProjectNotFound(_))
    ));
}

#[test]
fn project_link_rejects_invalid_and_conflicting_citekeys() {
    let entry_a = EntryId::generate();
    let entry_b = EntryId::generate();
    let mut project = ProjectLink::new("Draft", "refs.bib".into());

    assert!(matches!(
        project.link_entry("  ", entry_a, None),
        Err(CoreError::InvalidCitekey(_))
    ));
    assert!(matches!(
        project.link_entry("bad key", entry_a, None),
        Err(CoreError::InvalidCitekey(_))
    ));

    project.link_entry("k1", entry_a, None).unwrap();
    // Re-linking the same citekey to the same entry updates the snapshot cleanly.
    project.link_entry("k1", entry_a, None).unwrap();
    // Re-linking the same citekey to a different entry is refused.
    assert!(matches!(
        project.link_entry("k1", entry_b, None),
        Err(CoreError::DuplicateCitekey { .. })
    ));
}

#[test]
fn doctor_reports_healthy_library_and_all_broken_links() {
    let dir = tempdir().unwrap();
    let store = FsStore::open(dir.path().join("library")).unwrap();

    let pdf_path = dir.path().join("pdfs/wiles1995.pdf");
    let note_path = dir.path().join("notes/2027-01-01-wiles.md");
    let bib_path = dir.path().join("paper/refs.bib");
    fs::create_dir_all(pdf_path.parent().unwrap()).unwrap();
    fs::create_dir_all(note_path.parent().unwrap()).unwrap();
    fs::create_dir_all(bib_path.parent().unwrap()).unwrap();
    fs::write(&pdf_path, b"%PDF").unwrap();
    fs::write(&note_path, b"# Notes\n").unwrap();
    fs::write(&bib_path, b"@article{wiles1995,}\n").unwrap();

    let mut entry = sample_entry();
    entry.attachments.push(Attachment {
        path: pdf_path.clone(),
        role: AttachmentRole::Published,
        sha256: None,
    });
    entry.notes.push(NoteLink {
        path: note_path.clone(),
        label: Some("Reading notes".into()),
    });
    store.save_entry(&entry).unwrap();

    let mut project = ProjectLink::new("Paper", bib_path.clone());
    project.link_entry("wiles1995", entry.id, None).unwrap();
    store.save_project(&project).unwrap();

    let healthy = run_doctor(&store).unwrap();
    assert!(healthy.is_healthy());
    assert_eq!(healthy.entries_checked, 1);
    assert_eq!(healthy.projects_checked, 1);

    // Move the project and remove files, plus add a dangling mapping.
    let missing_entry = EntryId::generate();
    project.link_entry("ghost", missing_entry, None).unwrap();
    store.save_project(&project).unwrap();
    fs::remove_file(&bib_path).unwrap();
    fs::remove_file(&pdf_path).unwrap();
    fs::remove_file(&note_path).unwrap();

    let report = run_doctor(&store).unwrap();
    assert!(!report.is_healthy());
    assert_eq!(report.issues.len(), 4);
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        DoctorIssueKind::MissingProjectBib { project_id, .. } if *project_id == project.id
    )));
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        DoctorIssueKind::DanglingProjectMapping { citekey, entry_id, .. }
            if citekey == "ghost" && *entry_id == missing_entry
    )));
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        DoctorIssueKind::MissingAttachment { path, .. } if path == &pdf_path
    )));
    assert!(report.issues.iter().any(|i| matches!(
        &i.kind,
        DoctorIssueKind::MissingNote { path, .. } if path == &note_path
    )));

    // Re-linking fixes MissingProjectBib without losing mappings.
    let moved_bib = dir.path().join("moved/refs.bib");
    fs::create_dir_all(moved_bib.parent().unwrap()).unwrap();
    fs::write(&moved_bib, b"@article{wiles1995,}\n").unwrap();
    store.relink_project(project.id, moved_bib).unwrap();
    let after_relink = run_doctor(&store).unwrap();
    assert!(
        !after_relink
            .issues
            .iter()
            .any(|i| matches!(&i.kind, DoctorIssueKind::MissingProjectBib { .. }))
    );
}
