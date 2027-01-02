use crate::{
    BaseSnapshot, CoreError, Entry, EntryResolution, EntryType, FsStore, LibraryStore, Metadata,
    PartialDate, Person, ProjectLink, ResolutionStrategy, apply_decisions, apply_sync, parse_bib,
    plan_sync, replace_bib_entries, resolve_entry,
};
use std::collections::BTreeMap;
use std::fs;
use tempfile::tempdir;

fn sample_bib() -> &'static str {
    "% Project header comment\n\
@article{first_key,\n\
  author = {Wiles, Andrew},\n\
  title = {Modular elliptic curves},\n\
  journal = {Annals of Mathematics},\n\
  year = {1995},\n\
  pages = {443-551},\n\
  doi = {10.2307/2118559}\n\
}\n\
\n\
% Keep this untouched entry verbatim\n\
@book{second_key,\n\
  author = {Knuth, Donald},\n\
  title = {The Art of Computer Programming},\n\
  year = {1968}\n\
}\n"
}

#[test]
fn replace_bib_entries_preserves_comments_and_untouched_entries() {
    let mut updated = Metadata::new(EntryType::Article);
    updated.title = Some("Modular Elliptic Curves".into());
    updated.authors = vec![Person {
        family: "Wiles".into(),
        given: Some("Andrew".into()),
    }];
    updated.date = Some(PartialDate::new(1995, None, None));
    updated.page_range = Some("443-551".into());

    let mut updates = BTreeMap::new();
    updates.insert("first_key".to_string(), updated);

    let out = replace_bib_entries(sample_bib(), &updates).unwrap();
    assert!(out.starts_with("% Project header comment\n@article{first_key,"));
    assert!(out.contains("title = {{Modular Elliptic Curves}}"));
    assert!(
        !out.contains("\n}}"),
        "extra closing brace produced:\n{out}"
    );
    assert!(out.contains("% Keep this untouched entry verbatim\n@book{second_key,"));
    assert!(out.contains("title = {The Art of Computer Programming}"));
    // Repeated replacements must be strictly idempotent.
    let out2 = replace_bib_entries(&out, &updates).unwrap();
    assert_eq!(out2, out);
}

#[test]
fn apply_sync_updates_library_bib_and_bases_to_converge_to_unchanged() {
    let dir = tempdir().unwrap();
    let store = FsStore::open(dir.path().join("library")).unwrap();
    let bib_path = dir.path().join("paper/refs.bib");
    fs::create_dir_all(bib_path.parent().unwrap()).unwrap();
    fs::write(&bib_path, sample_bib()).unwrap();

    let records = parse_bib(sample_bib()).unwrap();
    let mut project = ProjectLink::new("Paper", bib_path.clone());
    for record in &records {
        let entry = Entry::new(record.metadata.clone());
        store.save_entry(&entry).unwrap();
        project
            .link_entry(
                &record.citekey,
                entry.id,
                Some(BaseSnapshot {
                    metadata: record.metadata.clone(),
                }),
            )
            .unwrap();
    }
    store.save_project(&project).unwrap();

    // Library edits first_key (push) while project edits second_key (pull).
    let first_id = project.mappings["first_key"].entry_id;
    let mut first_entry = store.load_entry(first_id).unwrap();
    first_entry.metadata.language = Some("en".into());
    store.save_entry(&first_entry).unwrap();

    let edited_bib = sample_bib().replace("1968", "1973");
    fs::write(&bib_path, &edited_bib).unwrap();

    let bib_records = parse_bib(&edited_bib).unwrap();
    let entries = store.list_entries().unwrap();
    let plan = plan_sync(&project, &entries, &bib_records);
    assert!(!plan.has_conflicts());
    assert_eq!(plan.summary.push_to_project, 1);
    assert_eq!(plan.summary.pull_from_project, 1);

    let applied = apply_sync(&store, &mut project, &edited_bib, &plan).unwrap();
    assert_eq!(applied.library_updated, 1);
    assert_eq!(applied.project_updated, 1);
    assert_eq!(applied.bases_updated, 2);
    assert!(applied.bib_rewritten);

    // Check library got the pulled change and .bib got the pushed change.
    let second_id = project.mappings["second_key"].entry_id;
    let second_entry = store.load_entry(second_id).unwrap();
    assert_eq!(second_entry.metadata.date.map(|d| d.year), Some(1973));
    let new_bib_text = fs::read_to_string(&bib_path).unwrap();
    assert!(new_bib_text.contains("language = {en}"));
    assert!(new_bib_text.contains("% Project header comment"));

    // Re-running plan_sync immediately afterwards reports everything unchanged.
    let re_bib = parse_bib(&new_bib_text).unwrap();
    let re_entries = store.list_entries().unwrap();
    let re_plan = plan_sync(&project, &re_entries, &re_bib);
    assert_eq!(re_plan.summary.unchanged, 2);
    assert_eq!(re_plan.summary.conflicts, 0);
}

#[test]
fn apply_sync_refuses_to_write_when_conflicts_exist() {
    let dir = tempdir().unwrap();
    let store = FsStore::open(dir.path().join("library")).unwrap();
    let bib_path = dir.path().join("paper/refs.bib");
    fs::create_dir_all(bib_path.parent().unwrap()).unwrap();
    fs::write(&bib_path, sample_bib()).unwrap();

    let records = parse_bib(sample_bib()).unwrap();
    let mut project = ProjectLink::new("Paper", bib_path.clone());
    let first = &records[0];
    let mut entry = Entry::new(first.metadata.clone());
    entry.metadata.page_range = Some("443-552".into());
    store.save_entry(&entry).unwrap();
    project
        .link_entry(
            &first.citekey,
            entry.id,
            Some(BaseSnapshot {
                metadata: first.metadata.clone(),
            }),
        )
        .unwrap();
    store.save_project(&project).unwrap();

    let edited_bib = sample_bib().replace("443-551", "444-551");
    fs::write(&bib_path, &edited_bib).unwrap();
    let bib_records = parse_bib(&edited_bib).unwrap();
    let plan = plan_sync(&project, &[entry], &bib_records);
    assert!(plan.has_conflicts());

    let err = apply_sync(&store, &mut project, &edited_bib, &plan).unwrap_err();
    assert!(matches!(err, CoreError::SyncConflicts(1)));
    // The `.bib` file on disk must remain untouched.
    assert_eq!(fs::read_to_string(&bib_path).unwrap(), edited_bib);
}

#[test]
fn resolve_entry_keep_library_pushes_master_and_clears_diff() {
    let dir = tempdir().unwrap();
    let store = FsStore::open(dir.path().join("library")).unwrap();
    let bib_path = dir.path().join("paper/refs.bib");
    fs::create_dir_all(bib_path.parent().unwrap()).unwrap();
    let bad_bib = sample_bib().replace("Modular elliptic curves", "Modular  e lliptic curves");
    fs::write(&bib_path, &bad_bib).unwrap();

    let initial = parse_bib(sample_bib()).unwrap();
    let first = &initial[0];
    let entry = Entry::new(first.metadata.clone());
    store.save_entry(&entry).unwrap();
    let mut project = ProjectLink::new("Paper", bib_path.clone());
    project
        .link_entry(
            &first.citekey,
            entry.id,
            Some(BaseSnapshot {
                metadata: first.metadata.clone(),
            }),
        )
        .unwrap();
    store.save_project(&project).unwrap();

    let bad_records = parse_bib(&bad_bib).unwrap();
    resolve_entry(
        &store,
        &mut project,
        &bad_bib,
        "first_key",
        entry.id,
        &bad_records[0].metadata,
        ResolutionStrategy::KeepLibrary,
    )
    .unwrap();

    let fixed_bib = fs::read_to_string(&bib_path).unwrap();
    assert!(fixed_bib.contains("Modular elliptic curves"));
    assert!(fixed_bib.contains("% Keep this untouched entry verbatim"));
}

#[test]
fn apply_decisions_handles_merged_and_ignore_atomically() {
    let dir = tempdir().unwrap();
    let store = FsStore::open(dir.path().join("library")).unwrap();
    let bib_path = dir.path().join("paper/refs.bib");
    fs::create_dir_all(bib_path.parent().unwrap()).unwrap();
    fs::write(&bib_path, sample_bib()).unwrap();

    let records = parse_bib(sample_bib()).unwrap();
    let mut project = ProjectLink::new("Paper", bib_path.clone());
    for record in &records {
        let entry = Entry::new(record.metadata.clone());
        store.save_entry(&entry).unwrap();
        project
            .link_entry(
                &record.citekey,
                entry.id,
                Some(BaseSnapshot {
                    metadata: record.metadata.clone(),
                }),
            )
            .unwrap();
    }
    store.save_project(&project).unwrap();

    let first_id = project.mappings["first_key"].entry_id;
    let mut merged = store.load_entry(first_id).unwrap().metadata;
    merged.title = Some("Merged Title".into());
    merged.page_range = Some("443-552".into());

    let edited_bib = sample_bib().replace("443-551", "443-552");
    fs::write(&bib_path, &edited_bib).unwrap();
    let edited_records = parse_bib(&edited_bib).unwrap();
    let entries = store.list_entries().unwrap();
    let plan = plan_sync(&project, &entries, &edited_records);
    let mut decisions = BTreeMap::new();
    decisions.insert(
        "first_key".to_string(),
        EntryResolution::Merged(Box::new(merged)),
    );
    decisions.insert("second_key".to_string(), EntryResolution::Ignore);

    let result = apply_decisions(&store, &mut project, &edited_bib, &plan, &decisions).unwrap();
    assert_eq!(result.library_updated, 1);
    assert_eq!(result.project_updated, 1);
    assert_eq!(result.bases_updated, 1);
    assert!(result.bib_rewritten);

    assert_eq!(
        store
            .load_entry(first_id)
            .unwrap()
            .metadata
            .title
            .as_deref(),
        Some("Merged Title")
    );
    let bib_after = fs::read_to_string(&bib_path).unwrap();
    assert!(bib_after.contains("Merged Title"));
    assert!(bib_after.contains("443-552"));
    assert!(bib_after.contains("The Art of Computer Programming"));
}
