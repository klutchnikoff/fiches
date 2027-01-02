use crate::error::{CoreError, Result};
use crate::model::{Container, EntryType, Identifiers, Metadata, PartialDate, Person, Publisher};
use biblatex::{
    Bibliography, ChunksExt, DateValue, Entry as BibEntry, EntryType as BibEntryType,
    PermissiveType, RawBibliography,
};
use std::collections::BTreeMap;

/// A single entry read from or formatted for a project `.bib` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BibRecord {
    pub citekey: String,
    pub metadata: Metadata,
}

/// Replace only the specified entries in `source`, preserving exact local
/// `citekey`s, comments, whitespace, and untouched entries.
pub fn replace_bib_entries(source: &str, updates: &BTreeMap<String, Metadata>) -> Result<String> {
    if updates.is_empty() {
        return Ok(source.to_string());
    }
    let raw = RawBibliography::parse(source).map_err(|e| CoreError::BibParse(e.to_string()))?;
    let mut replacements: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for entry in raw.entries {
        if let Some(metadata) = updates.get(entry.v.key.v) {
            let formatted = format_bib_entry(entry.v.key.v, metadata);
            let trimmed = formatted.trim_end_matches('\n').to_string();
            // `biblatex::RawBibliography` spans exclude the entry's closing `}` or `)`.
            let mut end = entry.span.end;
            let rest = &source[end..];
            let trimmed_ws = rest.trim_start_matches([' ', '\t', '\r', '\n']);
            if trimmed_ws.starts_with('}') || trimmed_ws.starts_with(')') {
                end = source.len() - trimmed_ws.len() + 1;
            }
            replacements.push((entry.span.start..end, trimmed));
        }
    }
    // Apply replacements from end to start so earlier byte offsets stay valid.
    replacements.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut out = source.to_string();
    for (span, replacement) in replacements {
        if span.end <= out.len()
            && out.is_char_boundary(span.start)
            && out.is_char_boundary(span.end)
        {
            out.replace_range(span, &replacement);
        }
    }
    Ok(out)
}

/// Parse a `.bib` file into normalized [`BibRecord`]s while preserving exact
/// local `citekey`s.
pub fn parse_bib(source: &str) -> Result<Vec<BibRecord>> {
    let bibliography =
        Bibliography::parse(source).map_err(|e| CoreError::BibParse(e.to_string()))?;
    let mut records = Vec::with_capacity(bibliography.len());
    for entry in bibliography.iter() {
        records.push(BibRecord {
            citekey: entry.key.clone(),
            metadata: entry_to_metadata(entry),
        });
    }
    Ok(records)
}

/// Format a [`Metadata`] record as a BibTeX entry using the caller's exact
/// local `citekey`.
pub fn format_bib_entry(citekey: &str, metadata: &Metadata) -> String {
    let (bib_type, container_field) = match (
        metadata.entry_type,
        metadata.container.as_ref().map(|c| c.entry_type),
    ) {
        (EntryType::Article, Some(EntryType::Proceedings)) => ("inproceedings", Some("booktitle")),
        (EntryType::Article, _) => ("article", Some("journal")),
        (EntryType::Chapter, _) => ("incollection", Some("booktitle")),
        (EntryType::Book, _) => ("book", None),
        (EntryType::Proceedings, _) => ("proceedings", None),
        (EntryType::Periodical, _) => ("periodical", None),
        (EntryType::Thesis, _) => ("phdthesis", None),
        (EntryType::Report, _) => ("techreport", None),
        (EntryType::Web, _) => ("online", None),
        (EntryType::Repository, _) => ("software", None),
        (EntryType::Misc, _) => ("misc", None),
    };

    let mut fields: Vec<(&str, String)> = Vec::new();
    if let Some(title) = non_empty(metadata.title.as_deref()) {
        fields.push(("title", format!("{{{title}}}")));
    }
    if !metadata.authors.is_empty() {
        fields.push(("author", format_people(&metadata.authors)));
    }
    let editors = if !metadata.editors.is_empty() {
        &metadata.editors
    } else if let Some(container) = &metadata.container {
        &container.editors
    } else {
        &metadata.editors
    };
    if !editors.is_empty() {
        fields.push(("editor", format_people(editors)));
    }
    if let Some(date) = metadata.date {
        fields.push(("year", date.year.to_string()));
        if let Some(month) = date.month {
            fields.push(("month", format!("{month:02}")));
        }
    }
    if let (Some(field), Some(container)) = (container_field, metadata.container.as_ref()) {
        if let Some(title) = non_empty(container.title.as_deref()) {
            fields.push((field, title.to_string()));
        }
        if let Some(volume) = non_empty(container.volume.as_deref()) {
            fields.push(("volume", volume.to_string()));
        }
        if let Some(issue) = non_empty(container.issue.as_deref()) {
            fields.push(("number", issue.to_string()));
        }
    } else {
        if let Some(volume) = non_empty(metadata.volume.as_deref()) {
            fields.push(("volume", volume.to_string()));
        }
        if let Some(issue) = non_empty(metadata.issue.as_deref()) {
            fields.push(("number", issue.to_string()));
        }
    }
    if let Some(pages) = non_empty(metadata.page_range.as_deref()) {
        fields.push(("pages", pages.to_string()));
    }
    let publisher = metadata.publisher.as_ref().or_else(|| {
        metadata
            .container
            .as_ref()
            .and_then(|c| c.publisher.as_ref())
    });
    if let Some(publisher) = publisher {
        fields.push(("publisher", publisher.name.clone()));
        if let Some(location) = non_empty(publisher.location.as_deref()) {
            fields.push(("address", location.to_string()));
        }
    }
    if let Some(edition) = non_empty(metadata.edition.as_deref()) {
        fields.push(("edition", edition.to_string()));
    }
    if let Some(version) = non_empty(metadata.version.as_deref()) {
        fields.push(("version", version.to_string()));
    }
    if let Some(language) = non_empty(metadata.language.as_deref()) {
        fields.push(("language", language.to_string()));
    }
    if let Some(url) = non_empty(metadata.url.as_deref()) {
        fields.push(("url", url.to_string()));
    }
    let isbn = metadata.identifiers.isbn.as_deref().or_else(|| {
        metadata
            .container
            .as_ref()
            .and_then(|c| c.identifiers.isbn.as_deref())
    });
    let issn = metadata.identifiers.issn.as_deref().or_else(|| {
        metadata
            .container
            .as_ref()
            .and_then(|c| c.identifiers.issn.as_deref())
    });
    if let Some(doi) = non_empty(metadata.identifiers.doi.as_deref()) {
        fields.push(("doi", doi.to_string()));
    }
    if let Some(isbn) = non_empty(isbn) {
        fields.push(("isbn", isbn.to_string()));
    }
    if let Some(issn) = non_empty(issn) {
        fields.push(("issn", issn.to_string()));
    }
    if let Some(arxiv) = non_empty(metadata.identifiers.arxiv.as_deref()) {
        fields.push(("eprint", arxiv.to_string()));
    }

    let mut out = format!("@{bib_type}{{{citekey}");
    for (name, value) in fields {
        out.push_str(",\n  ");
        out.push_str(name);
        out.push_str(" = {");
        out.push_str(&value);
        out.push('}');
    }
    out.push_str("\n}\n");
    out
}

fn entry_to_metadata(entry: &BibEntry) -> Metadata {
    let (entry_type, container_type) = map_entry_type(&entry.entry_type);
    let mut metadata = Metadata::new(entry_type);

    metadata.title = entry
        .title()
        .ok()
        .map(|t| collapse_whitespace(&t.format_verbatim()))
        .filter(|s| !s.is_empty());
    metadata.authors = entry
        .author()
        .ok()
        .as_deref()
        .map(convert_people)
        .unwrap_or_default();
    metadata.date = extract_date(entry);
    metadata.page_range = entry
        .pages()
        .ok()
        .map(|p| match p {
            PermissiveType::Typed(ranges) => ranges
                .into_iter()
                .map(|r| {
                    if r.start == r.end {
                        r.start.to_string()
                    } else {
                        format!("{}-{}", r.start, r.end)
                    }
                })
                .collect::<Vec<_>>()
                .join(", "),
            PermissiveType::Chunks(chunks) => collapse_whitespace(&chunks.format_verbatim()),
        })
        .filter(|s| !s.is_empty());
    metadata.edition = entry
        .edition()
        .ok()
        .map(|e| match e {
            PermissiveType::Typed(n) => n.to_string(),
            PermissiveType::Chunks(chunks) => chunks.format_verbatim(),
        })
        .filter(|s| !s.trim().is_empty());
    metadata.version = chunk_field(entry, "version");
    metadata.language = chunk_field(entry, "language");
    metadata.url = entry.url().ok().filter(|s| !s.trim().is_empty());
    metadata.identifiers.doi = entry.doi().ok().filter(|s| !s.trim().is_empty());
    metadata.identifiers.arxiv = chunk_field(entry, "eprint");

    let publisher = extract_publisher(entry);
    let volume = entry
        .volume()
        .ok()
        .map(|v| match v {
            PermissiveType::Typed(n) => n.to_string(),
            PermissiveType::Chunks(chunks) => chunks.format_verbatim(),
        })
        .filter(|s| !s.trim().is_empty());
    let issue = entry
        .number()
        .ok()
        .map(|c| c.format_verbatim())
        .filter(|s| !s.trim().is_empty());
    let editors = entry
        .editors()
        .ok()
        .and_then(|groups| {
            groups
                .into_iter()
                .next()
                .map(|(people, _)| convert_people(&people))
        })
        .unwrap_or_default();
    let isbn = chunk_field(entry, "isbn");
    let issn = chunk_field(entry, "issn");

    if let Some(parent_type) = container_type {
        let title = match parent_type {
            EntryType::Periodical => entry
                .journal()
                .ok()
                .map(|c| collapse_whitespace(&c.format_verbatim()))
                .filter(|s| !s.is_empty()),
            _ => entry
                .book_title()
                .ok()
                .map(|c| collapse_whitespace(&c.format_verbatim()))
                .filter(|s| !s.is_empty()),
        };
        metadata.container = Some(Container {
            entry_type: parent_type,
            title,
            volume,
            issue,
            date: metadata.date,
            publisher,
            editors,
            identifiers: Identifiers {
                isbn,
                issn,
                ..Identifiers::default()
            },
        });
    } else {
        metadata.publisher = publisher;
        metadata.volume = volume;
        metadata.issue = issue;
        metadata.editors = editors;
        metadata.identifiers.isbn = isbn;
        metadata.identifiers.issn = issn;
    }

    metadata
}

fn map_entry_type(kind: &BibEntryType) -> (EntryType, Option<EntryType>) {
    match kind {
        BibEntryType::Article => (EntryType::Article, Some(EntryType::Periodical)),
        BibEntryType::InProceedings | BibEntryType::Proceedings => {
            if matches!(kind, BibEntryType::InProceedings) {
                (EntryType::Article, Some(EntryType::Proceedings))
            } else {
                (EntryType::Proceedings, None)
            }
        }
        BibEntryType::InCollection | BibEntryType::InBook => {
            (EntryType::Chapter, Some(EntryType::Book))
        }
        BibEntryType::Book | BibEntryType::Booklet => (EntryType::Book, None),
        BibEntryType::Periodical => (EntryType::Periodical, None),
        BibEntryType::Thesis | BibEntryType::MastersThesis | BibEntryType::PhdThesis => {
            (EntryType::Thesis, None)
        }
        BibEntryType::Report | BibEntryType::TechReport => (EntryType::Report, None),
        BibEntryType::Online => (EntryType::Web, None),
        BibEntryType::Software | BibEntryType::Dataset => (EntryType::Repository, None),
        _ => (EntryType::Misc, None),
    }
}

fn convert_people(people: &[biblatex::Person]) -> Vec<Person> {
    people
        .iter()
        .filter_map(|p| {
            let family = if p.prefix.trim().is_empty() {
                p.name.trim().to_string()
            } else {
                format!("{} {}", p.prefix.trim(), p.name.trim())
            };
            let given = (!p.given_name.trim().is_empty()).then(|| p.given_name.trim().to_string());
            Person::new(family, given)
        })
        .collect()
}

fn format_people(people: &[Person]) -> String {
    people
        .iter()
        .map(|p| match &p.given {
            Some(given) => format!("{}, {given}", p.family),
            None => format!("{{{}}}", p.family),
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

fn extract_date(entry: &BibEntry) -> Option<PartialDate> {
    let Ok(PermissiveType::Typed(date)) = entry.date() else {
        return None;
    };
    let DateValue::At(d) = date.value else {
        return None;
    };
    let month = d.month.map(|m| m.saturating_add(1));
    let day = d.day.map(|day| day.saturating_add(1));
    Some(PartialDate::new(d.year, month, day))
}

fn extract_publisher(entry: &BibEntry) -> Option<Publisher> {
    let name = entry
        .publisher()
        .ok()
        .and_then(|pubs| pubs.into_iter().next())
        .map(|chunks| collapse_whitespace(&chunks.format_verbatim()))
        .filter(|s| !s.is_empty())?;
    let location = entry
        .location()
        .ok()
        .map(|chunks| collapse_whitespace(&chunks.format_verbatim()))
        .filter(|s| !s.is_empty());
    Some(Publisher { name, location })
}

fn chunk_field(entry: &BibEntry, key: &str) -> Option<String> {
    entry
        .get(key)
        .map(|chunks| collapse_whitespace(&chunks.format_verbatim()))
        .filter(|s| !s.is_empty())
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn non_empty(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|v| !v.is_empty())
}
