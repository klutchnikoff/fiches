use crate::app::App;
use crate::theme::Theme;
use fiches_core::{
    Container, EntryId, Identifiers, MatchReason, MatchStrength, Metadata, MetadataField,
    PartialDate, Person, Publisher,
};
use fiches_i18n::tr;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use serde_json::Value;
use std::path::Path;

pub(crate) fn diff_metadata_fields(
    before: &Metadata,
    after: &Metadata,
) -> Vec<(MetadataField, String, String)> {
    before
        .differing_fields(after)
        .into_iter()
        .map(|field| {
            (
                field,
                format_metadata_field(before, field),
                format_metadata_field(after, field),
            )
        })
        .collect()
}

fn format_metadata_field(meta: &Metadata, field: MetadataField) -> String {
    match field {
        MetadataField::EntryType => format!("{:?}", meta.entry_type),
        MetadataField::Title => fmt_opt_str(&meta.title),
        MetadataField::Authors => fmt_people(&meta.authors),
        MetadataField::Editors => fmt_people(&meta.editors),
        MetadataField::Date => fmt_opt_date(&meta.date),
        MetadataField::Container => fmt_opt_container(&meta.container),
        MetadataField::Publisher => fmt_opt_publisher(&meta.publisher),
        MetadataField::PageRange => fmt_opt_str(&meta.page_range),
        MetadataField::Volume => fmt_opt_str(&meta.volume),
        MetadataField::Issue => fmt_opt_str(&meta.issue),
        MetadataField::Edition => fmt_opt_str(&meta.edition),
        MetadataField::Version => fmt_opt_str(&meta.version),
        MetadataField::Language => fmt_opt_str(&meta.language),
        MetadataField::Url => fmt_opt_str(&meta.url),
        MetadataField::Identifiers => fmt_identifiers(&meta.identifiers),
    }
}

fn fmt_opt_str(value: &Option<String>) -> String {
    value
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("—")
        .to_string()
}

fn fmt_people(people: &[Person]) -> String {
    if people.is_empty() {
        return "—".to_string();
    }
    people
        .iter()
        .map(Person::display_name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn fmt_opt_date(date: &Option<PartialDate>) -> String {
    date.map(|d| d.to_string())
        .unwrap_or_else(|| "—".to_string())
}

fn fmt_opt_publisher(publisher: &Option<Publisher>) -> String {
    match publisher {
        None => "—".to_string(),
        Some(p) => match &p.location {
            Some(loc) => format!("{}, {loc}", p.name),
            None => p.name.clone(),
        },
    }
}

fn fmt_opt_container(container: &Option<Container>) -> String {
    let Some(c) = container else {
        return "—".to_string();
    };
    let mut parts = Vec::new();
    if let Some(title) = &c.title {
        parts.push(title.clone());
    }
    if let Some(vol) = &c.volume {
        parts.push(format!("vol. {vol}"));
    }
    if let Some(issue) = &c.issue {
        parts.push(format!("no. {issue}"));
    }
    if let Some(pub_) = &c.publisher {
        parts.push(pub_.name.clone());
    }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(", ")
    }
}

fn fmt_identifiers(ids: &Identifiers) -> String {
    let mut parts = Vec::new();
    for (label, value) in [
        ("DOI", &ids.doi),
        ("ISBN", &ids.isbn),
        ("ISSN", &ids.issn),
        ("arXiv", &ids.arxiv),
        ("zbMATH", &ids.zbmath),
        ("Cairn", &ids.cairn),
        ("HAL", &ids.hal),
    ] {
        if let Some(v) = value {
            parts.push(format!("{label}: {v}"));
        }
    }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(", ")
    }
}

pub(super) fn format_json_value(value: &Value) -> String {
    match value {
        Value::Null => "—".to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

pub(super) fn colored_spans_line(
    label: &str,
    color: Color,
    mut value_spans: Vec<Span<'static>>,
) -> Line<'static> {
    let mut spans = Vec::with_capacity(value_spans.len() + 1);
    spans.push(Span::styled(
        format!("{label}: "),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    ));
    spans.append(&mut value_spans);
    Line::from(spans)
}

/// Highlight only the differing middle segment between `old` and `new`
/// (common prefix and suffix stay unhighlighted).
pub(crate) fn inline_diff_spans(
    old: &str,
    new: &str,
    old_color: Color,
    new_color: Color,
) -> (Vec<Span<'static>>, Vec<Span<'static>>) {
    let old_chars: Vec<char> = old.chars().collect();
    let new_chars: Vec<char> = new.chars().collect();
    let mut prefix = 0;
    while prefix < old_chars.len()
        && prefix < new_chars.len()
        && old_chars[prefix] == new_chars[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_chars.len() - prefix
        && suffix < new_chars.len() - prefix
        && old_chars[old_chars.len() - 1 - suffix] == new_chars[new_chars.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let build = |chars: &[char], color: Color| {
        let mid_end = chars.len() - suffix;
        let pre: String = chars[..prefix].iter().collect();
        let mid: String = chars[prefix..mid_end].iter().collect();
        let suf: String = chars[mid_end..].iter().collect();
        let mut spans = Vec::new();
        if !pre.is_empty() {
            spans.push(Span::raw(pre));
        }
        if !mid.is_empty() {
            spans.push(Span::styled(
                mid,
                Style::default()
                    .fg(color)
                    .add_modifier(Modifier::REVERSED | Modifier::BOLD),
            ));
        }
        if !suf.is_empty() {
            spans.push(Span::raw(suf));
        }
        spans
    };

    (build(&old_chars, old_color), build(&new_chars, new_color))
}

pub(super) fn labeled(label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("{label}: "),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(value.to_string()),
    ])
}

pub(super) fn entry_display_label(app: &App, id: EntryId) -> String {
    let Some(entry) = app.entries.iter().find(|e| e.id == id) else {
        return id.to_string();
    };
    let title = entry.metadata.title.as_deref().unwrap_or("(untitled)");
    match entry.metadata.date {
        Some(date) => format!("{title} ({})", date.year),
        None => title.to_string(),
    }
}

pub(super) fn duplicate_strength_label(strength: MatchStrength) -> String {
    match strength {
        MatchStrength::ExactIdentifier => tr!("label-duplicate-exact"),
        MatchStrength::ProbableMetadata => tr!("label-duplicate-possible"),
    }
}

pub(super) fn duplicate_strength_color(strength: MatchStrength) -> Color {
    let theme = Theme::tokyo_night();
    match strength {
        MatchStrength::ExactIdentifier => theme.conflict,
        MatchStrength::ProbableMetadata => theme.project,
    }
}

pub(super) fn format_reasons(reasons: &[MatchReason]) -> String {
    reasons
        .iter()
        .map(|reason| match reason {
            MatchReason::Doi => tr!("label-reason-doi"),
            MatchReason::Isbn => tr!("label-reason-isbn"),
            MatchReason::Arxiv => tr!("label-reason-arxiv"),
            MatchReason::Zbmath => tr!("label-reason-zbmath"),
            MatchReason::Cairn => tr!("label-reason-cairn"),
            MatchReason::Hal => tr!("label-reason-hal"),
            MatchReason::TitleAuthorYear => tr!("label-reason-metadata"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Format a project `.bib` path with dimmed prefix/filename and highlighted
/// parent directory name.
pub(super) fn project_path_line(path: &Path) -> Line<'static> {
    let theme = Theme::tokyo_night();
    let dim = Style::default().fg(theme.muted);
    let highlight = Style::default()
        .fg(theme.project)
        .add_modifier(Modifier::BOLD);

    let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
        return Line::from(Span::styled(format!("  {}", path.display()), highlight));
    };
    let Some(parent) = path.parent() else {
        return Line::from(Span::styled(format!("  {file_name}"), highlight));
    };
    let Some(dir_name) = parent.file_name().and_then(|s| s.to_str()) else {
        return Line::from(vec![
            Span::styled("  ", dim),
            Span::styled(path.display().to_string(), highlight),
        ]);
    };

    let prefix = match parent.parent().and_then(|p| p.to_str()) {
        Some("") | None => String::new(),
        Some("/") => "/".to_string(),
        Some(p) => format!("{p}/"),
    };
    Line::from(vec![
        Span::styled(format!("  {prefix}"), dim),
        Span::styled(dir_name.to_string(), highlight),
        Span::styled(format!("/{file_name}"), dim),
    ])
}
