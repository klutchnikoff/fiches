//! Shared conversion adapter between `bibsource` and `fiches-core`.
//!
//! Keeps `fiches-core` free of online acquisition and async runtime dependencies
//! while avoiding duplicated conversion logic across CLI, TUI, and MCP adapters.

use fiches_core::{Container, EntryType, Identifiers, Metadata, PartialDate, Person, Publisher};

/// Convert typed metadata acquired by `bibsource` into the canonical
/// `fiches-core` domain model without losing structure.
pub fn to_core_metadata(src: &bibsource::Metadata) -> Metadata {
    Metadata {
        entry_type: map_entry_type(src.entry_type),
        title: src.title.clone(),
        authors: src.authors.iter().map(map_person).collect(),
        editors: src.editors.iter().map(map_person).collect(),
        date: src.date.map(map_date),
        container: src.container.as_ref().map(map_container),
        publisher: src.publisher.as_ref().map(map_publisher),
        page_range: src.page_range.clone(),
        volume: src.volume.clone(),
        issue: src.issue.clone(),
        edition: src.edition.clone(),
        version: src.version.clone(),
        language: src.language.clone(),
        url: src.url.clone(),
        identifiers: map_identifiers(&src.identifiers),
    }
}

fn map_entry_type(kind: bibsource::EntryType) -> EntryType {
    match kind {
        bibsource::EntryType::Article => EntryType::Article,
        bibsource::EntryType::Chapter => EntryType::Chapter,
        bibsource::EntryType::Book => EntryType::Book,
        bibsource::EntryType::Proceedings => EntryType::Proceedings,
        bibsource::EntryType::Periodical => EntryType::Periodical,
        bibsource::EntryType::Thesis => EntryType::Thesis,
        bibsource::EntryType::Report => EntryType::Report,
        bibsource::EntryType::Web => EntryType::Web,
        bibsource::EntryType::Repository => EntryType::Repository,
        bibsource::EntryType::Misc => EntryType::Misc,
    }
}

fn map_person(person: &bibsource::Person) -> Person {
    Person {
        family: person.family.clone(),
        given: person.given.clone(),
    }
}

fn map_date(date: bibsource::PartialDate) -> PartialDate {
    PartialDate::new(date.year, date.month, date.day)
}

fn map_publisher(publisher: &bibsource::Publisher) -> Publisher {
    Publisher {
        name: publisher.name.clone(),
        location: publisher.location.clone(),
    }
}

fn map_identifiers(ids: &bibsource::Identifiers) -> Identifiers {
    Identifiers {
        doi: ids.doi.clone(),
        isbn: ids.isbn.clone(),
        issn: ids.issn.clone(),
        arxiv: None,
        zbmath: ids.zbmath.clone(),
        cairn: ids.cairn.clone(),
        hal: None,
    }
}

fn map_container(container: &bibsource::Container) -> Container {
    Container {
        entry_type: map_entry_type(container.entry_type),
        title: container.title.clone(),
        volume: container.volume.clone(),
        issue: container.issue.clone(),
        date: container.date.map(map_date),
        publisher: container.publisher.as_ref().map(map_publisher),
        editors: container.editors.iter().map(map_person).collect(),
        identifiers: map_identifiers(&container.identifiers),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bibsource_metadata_preserving_identifiers_and_container() {
        let mut src = bibsource::Metadata::new(bibsource::EntryType::Article);
        src.title = Some("Modular elliptic curves".into());
        src.authors = vec![bibsource::Person {
            family: "Wiles".into(),
            given: Some("Andrew".into()),
        }];
        src.date = Some(bibsource::PartialDate::new(1995, None, None));
        src.page_range = Some("443-551".into());
        src.identifiers = bibsource::Identifiers {
            doi: Some("10.2307/2118559".into()),
            zbmath: Some("0823.11029".into()),
            ..bibsource::Identifiers::default()
        };
        src.container = Some(bibsource::Container {
            entry_type: bibsource::EntryType::Periodical,
            title: Some("Annals of Mathematics".into()),
            volume: Some("141".into()),
            issue: Some("3".into()),
            date: Some(bibsource::PartialDate::new(1995, None, None)),
            publisher: None,
            editors: Vec::new(),
            identifiers: bibsource::Identifiers::default(),
        });

        let converted = to_core_metadata(&src);
        assert_eq!(converted.entry_type, EntryType::Article);
        assert_eq!(converted.title.as_deref(), Some("Modular elliptic curves"));
        assert_eq!(
            converted.identifiers.doi.as_deref(),
            Some("10.2307/2118559")
        );
        assert_eq!(converted.identifiers.zbmath.as_deref(), Some("0823.11029"));
        assert_eq!(
            converted
                .container
                .as_ref()
                .and_then(|c| c.title.as_deref()),
            Some("Annals of Mathematics")
        );
    }
}
