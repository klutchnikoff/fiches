use crate::{
    BaseSnapshot, BibRecord, Container, Entry, EntryType, Identifiers, Metadata, PartialDate,
    Person, ProjectLink, SyncAction, format_bib_entry, parse_bib, plan_sync,
};

fn base_article() -> Metadata {
    let mut m = Metadata::new(EntryType::Article);
    m.title = Some("Modular elliptic curves and Fermat's Last Theorem".into());
    m.authors = vec![Person {
        family: "Wiles".into(),
        given: Some("Andrew".into()),
    }];
    m.date = Some(PartialDate::new(1995, None, None));
    m.page_range = Some("443-551".into());
    m.container = Some(Container {
        entry_type: EntryType::Periodical,
        title: Some("Annals of Mathematics".into()),
        volume: Some("141".into()),
        issue: Some("3".into()),
        date: Some(PartialDate::new(1995, None, None)),
        publisher: None,
        editors: Vec::new(),
        identifiers: Identifiers::default(),
    });
    m.identifiers = Identifiers {
        doi: Some("10.2307/2118559".into()),
        ..Identifiers::default()
    };
    m
}

#[test]
fn bibtex_round_trip_preserves_local_citekey_and_core_fields() {
    let original = base_article();
    let rendered = format_bib_entry("wiles_local_key", &original);
    assert!(rendered.starts_with("@article{wiles_local_key,"));

    let parsed = parse_bib(&rendered).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].citekey, "wiles_local_key");
    assert_eq!(parsed[0].metadata.title, original.title);
    assert_eq!(parsed[0].metadata.authors, original.authors);
    assert_eq!(parsed[0].metadata.date, original.date);
    assert_eq!(parsed[0].metadata.page_range, original.page_range);
    assert_eq!(parsed[0].metadata.identifiers.doi, original.identifiers.doi);
    let container = parsed[0].metadata.container.as_ref().unwrap();
    assert_eq!(container.title.as_deref(), Some("Annals of Mathematics"));
    assert_eq!(container.volume.as_deref(), Some("141"));
    assert_eq!(container.issue.as_deref(), Some("3"));
}

#[test]
fn bibtex_parser_collapses_wrapping_and_repeated_whitespace() {
    let raw = "@article{k,\n  title = {Adaptive  estimation\n           with PDE   penalization},\n  journal = {Ann.   Math.},\n  publisher = {Springer,\n               Berlin},\n  year = {2020}\n}\n";
    let parsed = parse_bib(raw).unwrap();
    let m = &parsed[0].metadata;
    assert_eq!(
        m.title.as_deref(),
        Some("Adaptive estimation with PDE penalization")
    );
    assert_eq!(
        m.container.as_ref().and_then(|c| c.title.as_deref()),
        Some("Ann. Math.")
    );
    assert_eq!(
        m.container
            .as_ref()
            .and_then(|c| c.publisher.as_ref())
            .map(|p| p.name.as_str()),
        Some("Springer, Berlin")
    );
}

#[test]
fn three_way_sync_handles_unchanged_pull_push_and_disjoint_merge() {
    let base = base_article();

    // Unchanged
    let entry_unchanged = Entry::new(base.clone());
    // Pull from project (project changed pages)
    let entry_pull = Entry::new(base.clone());
    let mut bib_pull = base.clone();
    bib_pull.page_range = Some("443--551".into());
    // Push to project (library changed language)
    let mut lib_push = base.clone();
    lib_push.language = Some("en".into());
    let entry_push = Entry::new(lib_push);
    // Disjoint merge (library added url, project fixed title)
    let mut lib_merge = base.clone();
    lib_merge.url = Some("https://doi.org/10.2307/2118559".into());
    let entry_merge = Entry::new(lib_merge);
    let mut bib_merge = base.clone();
    bib_merge.title = Some("Modular Elliptic Curves and Fermat's Last Theorem".into());

    let mut project = ProjectLink::new("Paper", "refs.bib".into());
    project
        .link_entry(
            "k_unchanged",
            entry_unchanged.id,
            Some(BaseSnapshot {
                metadata: base.clone(),
            }),
        )
        .unwrap();
    project
        .link_entry(
            "k_pull",
            entry_pull.id,
            Some(BaseSnapshot {
                metadata: base.clone(),
            }),
        )
        .unwrap();
    project
        .link_entry(
            "k_push",
            entry_push.id,
            Some(BaseSnapshot {
                metadata: base.clone(),
            }),
        )
        .unwrap();
    project
        .link_entry(
            "k_merge",
            entry_merge.id,
            Some(BaseSnapshot {
                metadata: base.clone(),
            }),
        )
        .unwrap();

    let library = vec![entry_unchanged, entry_pull, entry_push, entry_merge];
    let bib = vec![
        BibRecord {
            citekey: "k_unchanged".into(),
            metadata: base.clone(),
        },
        BibRecord {
            citekey: "k_pull".into(),
            metadata: bib_pull,
        },
        BibRecord {
            citekey: "k_push".into(),
            metadata: base.clone(),
        },
        BibRecord {
            citekey: "k_merge".into(),
            metadata: bib_merge,
        },
    ];

    let plan = plan_sync(&project, &library, &bib);
    assert!(!plan.has_conflicts());
    assert_eq!(plan.summary.unchanged, 1);
    assert_eq!(plan.summary.pull_from_project, 1);
    assert_eq!(plan.summary.push_to_project, 1);
    assert_eq!(plan.summary.merged, 1);

    let merged = plan.items.iter().find(|i| i.citekey == "k_merge").unwrap();
    match &merged.action {
        SyncAction::Merged {
            merged,
            update_library,
            update_project,
            ..
        } => {
            assert!(*update_library);
            assert!(*update_project);
            assert_eq!(
                merged.title.as_deref(),
                Some("Modular Elliptic Curves and Fermat's Last Theorem")
            );
            assert_eq!(
                merged.url.as_deref(),
                Some("https://doi.org/10.2307/2118559")
            );
        }
        other => panic!("expected Merged, got {other:?}"),
    }
}

#[test]
fn three_way_sync_reports_conflicts_and_never_guesses() {
    let base = base_article();
    let mut lib_meta = base.clone();
    lib_meta.page_range = Some("443-552".into());
    let entry = Entry::new(lib_meta);

    let mut proj_meta = base.clone();
    proj_meta.page_range = Some("444-551".into());

    let mut project = ProjectLink::new("Paper", "refs.bib".into());
    project
        .link_entry("wiles_key", entry.id, Some(BaseSnapshot { metadata: base }))
        .unwrap();

    let plan = plan_sync(
        &project,
        &[entry],
        &[BibRecord {
            citekey: "wiles_key".into(),
            metadata: proj_meta,
        }],
    );

    assert!(plan.has_conflicts());
    assert_eq!(plan.summary.conflicts, 1);
    match &plan.items[0].action {
        SyncAction::Conflict { conflicts, .. } => {
            assert_eq!(conflicts.len(), 1);
            assert_eq!(conflicts[0].field, "page_range");
        }
        other => panic!("expected Conflict, got {other:?}"),
    }
}

#[test]
fn three_way_sync_surfaces_new_entries_with_doi_suggestions_and_missing_entries() {
    let existing = Entry::new(base_article());
    let ghost_id = crate::EntryId::generate();
    let mut project = ProjectLink::new("Paper", "refs.bib".into());
    project.link_entry("removed_key", ghost_id, None).unwrap();

    let new_in_bib = BibRecord {
        citekey: "coauthor_wiles".into(),
        metadata: base_article(),
    };

    let plan = plan_sync(&project, std::slice::from_ref(&existing), &[new_in_bib]);
    assert_eq!(plan.summary.new_in_project, 1);
    assert_eq!(plan.summary.missing_from_project, 1);

    let added = plan
        .items
        .iter()
        .find(|i| i.citekey == "coauthor_wiles")
        .unwrap();
    match &added.action {
        SyncAction::NewInProject {
            suggested_entry_ids,
            ..
        } => {
            assert_eq!(suggested_entry_ids, &vec![existing.id]);
        }
        other => panic!("expected NewInProject, got {other:?}"),
    }
}
