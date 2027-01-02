use crate::{
    DoctorIssueKind, Entry, EntryType, FsStore, Identifiers, LibraryStore, MatchReason,
    MatchStrength, Metadata, PartialDate, Person, find_library_duplicates, find_matches,
    run_doctor,
};
use tempfile::tempdir;

fn article(title: &str, family: &str, year: i32, identifiers: Identifiers) -> Metadata {
    let mut m = Metadata::new(EntryType::Article);
    m.title = Some(title.into());
    m.authors = vec![Person {
        family: family.into(),
        given: None,
    }];
    m.date = Some(PartialDate::new(year, None, None));
    m.identifiers = identifiers;
    m
}

#[test]
fn matches_exact_identifiers_across_normalization_variants() {
    let doi_entry = Entry::new(article(
        "First",
        "Wiles",
        1995,
        Identifiers {
            doi: Some("10.2307/2118559".into()),
            ..Identifiers::default()
        },
    ));
    let isbn_entry = Entry::new(article(
        "Book",
        "Knuth",
        1968,
        Identifiers {
            isbn: Some("978-2-8073-4053-4".into()),
            ..Identifiers::default()
        },
    ));
    let arxiv_entry = Entry::new(article(
        "Preprint",
        "Perelman",
        2002,
        Identifiers {
            arxiv: Some("arXiv:math/0211159v1".into()),
            ..Identifiers::default()
        },
    ));
    let library = vec![doi_entry.clone(), isbn_entry.clone(), arxiv_entry.clone()];

    let doi_hits = find_matches(
        &article(
            "Different title",
            "Other",
            1996,
            Identifiers {
                doi: Some("https://doi.org/10.2307/2118559".into()),
                ..Identifiers::default()
            },
        ),
        &library,
    );
    assert_eq!(doi_hits.len(), 1);
    assert_eq!(doi_hits[0].entry_id, doi_entry.id);
    assert_eq!(doi_hits[0].strength, MatchStrength::ExactIdentifier);
    assert_eq!(doi_hits[0].reasons, vec![MatchReason::Doi]);

    let isbn_hits = find_matches(
        &article(
            "Book",
            "Knuth",
            1968,
            Identifiers {
                isbn: Some("9782807340534".into()),
                ..Identifiers::default()
            },
        ),
        &library,
    );
    assert_eq!(isbn_hits.len(), 1);
    assert_eq!(isbn_hits[0].entry_id, isbn_entry.id);
    assert_eq!(isbn_hits[0].reasons, vec![MatchReason::Isbn]);

    let arxiv_hits = find_matches(
        &article(
            "Preprint revised",
            "Perelman",
            2003,
            Identifiers {
                arxiv: Some("math/0211159v3".into()),
                ..Identifiers::default()
            },
        ),
        &library,
    );
    assert_eq!(arxiv_hits.len(), 1);
    assert_eq!(arxiv_hits[0].entry_id, arxiv_entry.id);
    assert_eq!(arxiv_hits[0].reasons, vec![MatchReason::Arxiv]);
}

#[test]
fn matches_probable_metadata_folding_accents_and_nbsp_without_false_positives() {
    let existing = Entry::new(article(
        "Émancipation et formation\u{00a0}: une alliance en question",
        "Broussal",
        2019,
        Identifiers::default(),
    ));

    let same_work = article(
        "Emancipation et formation : une alliance en question",
        "BROUSSAL",
        2019,
        Identifiers::default(),
    );
    let hits = find_matches(&same_work, std::slice::from_ref(&existing));
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].strength, MatchStrength::ProbableMetadata);
    assert_eq!(hits[0].reasons, vec![MatchReason::TitleAuthorYear]);

    // Different year must not match.
    let diff_year = article(
        "Emancipation et formation : une alliance en question",
        "Broussal",
        2020,
        Identifiers::default(),
    );
    assert!(find_matches(&diff_year, std::slice::from_ref(&existing)).is_empty());

    // Different author must not match.
    let diff_author = article(
        "Emancipation et formation : une alliance en question",
        "Dupont",
        2019,
        Identifiers::default(),
    );
    assert!(find_matches(&diff_author, std::slice::from_ref(&existing)).is_empty());

    // Small typo/transposition in title and author still match probabilistically.
    let typo = article(
        "Emancipatoin et formation : une alliance en queston",
        "Brousal",
        2019,
        Identifiers::default(),
    );
    let typo_hits = find_matches(&typo, std::slice::from_ref(&existing));
    assert_eq!(typo_hits.len(), 1);
    assert_eq!(typo_hits[0].strength, MatchStrength::ProbableMetadata);

    // Clearly different title must not match even with the same author and year.
    let unrelated = article(
        "Pédagogie universitaire et numérique",
        "Broussal",
        2019,
        Identifiers::default(),
    );
    assert!(find_matches(&unrelated, &[existing]).is_empty());
}

#[test]
fn doctor_reports_potential_duplicates_in_library() {
    let dir = tempdir().unwrap();
    let store = FsStore::open(dir.path().join("library")).unwrap();

    let a = Entry::new(article(
        "Modular elliptic curves",
        "Wiles",
        1995,
        Identifiers {
            zbmath: Some("0823.11029".into()),
            ..Identifiers::default()
        },
    ));
    let b = Entry::new(article(
        "Modular elliptic curves and Fermat's Last Theorem",
        "Wiles",
        1995,
        Identifiers {
            zbmath: Some("0823.11029".into()),
            ..Identifiers::default()
        },
    ));
    store.save_entry(&a).unwrap();
    store.save_entry(&b).unwrap();

    let pairs = find_library_duplicates(&[a.clone(), b.clone()]);
    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].reasons, vec![MatchReason::Zbmath]);

    let report = run_doctor(&store).unwrap();
    assert!(!report.is_healthy());
    assert!(report.issues.iter().any(|issue| matches!(
        &issue.kind,
        DoctorIssueKind::PotentialDuplicate { strength, .. }
            if *strength == MatchStrength::ExactIdentifier
    )));
}
