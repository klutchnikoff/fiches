use fiches_core::{Container, EntryType, Identifiers, Metadata, PartialDate, Person, Publisher};

/// Convert typed metadata acquired by `bibsource` into the canonical
/// `fiches-core` domain model.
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
