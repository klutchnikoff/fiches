use crate::id::EntryId;
use crate::model::{Entry, Metadata};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use strsim::{jaro_winkler, normalized_damerau_levenshtein};
use unicode_normalization::UnicodeNormalization;

/// Minimum normalized Damerau-Levenshtein similarity between folded titles.
const MIN_TITLE_SIMILARITY: f64 = 0.90;
/// Minimum Jaro-Winkler similarity between folded author family names.
const MIN_AUTHOR_SIMILARITY: f64 = 0.92;

/// Confidence tier for a potential duplicate match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchStrength {
    /// At least one normalized external identifier matches exactly.
    ExactIdentifier,
    /// Normalized title, year, and at least one author family name match.
    ProbableMetadata,
}

/// Specific signal explaining why two references matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchReason {
    Doi,
    Isbn,
    Arxiv,
    Zbmath,
    Cairn,
    Hal,
    TitleAuthorYear,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateMatch {
    pub entry_id: EntryId,
    pub strength: MatchStrength,
    pub reasons: Vec<MatchReason>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicatePair {
    pub first: EntryId,
    pub second: EntryId,
    pub strength: MatchStrength,
    pub reasons: Vec<MatchReason>,
}

/// Find existing library entries matching `candidate`, sorted by confidence
/// (`ExactIdentifier` before `ProbableMetadata`) and then by `EntryId`.
///
/// This function never merges or mutates entries.
pub fn find_matches(candidate: &Metadata, library: &[Entry]) -> Vec<DuplicateMatch> {
    let mut matches = Vec::new();
    for entry in library {
        if let Some((strength, reasons)) = compare_metadata(candidate, &entry.metadata) {
            matches.push(DuplicateMatch {
                entry_id: entry.id,
                strength,
                reasons,
            });
        }
    }
    matches.sort_by_key(|m| (m.strength, m.entry_id));
    matches
}

/// Scan the personal library for pairs of potentially duplicate entries.
pub fn find_library_duplicates(library: &[Entry]) -> Vec<DuplicatePair> {
    let mut pairs = Vec::new();
    for (idx, first) in library.iter().enumerate() {
        for second in &library[idx + 1..] {
            if let Some((strength, reasons)) = compare_metadata(&first.metadata, &second.metadata) {
                let (a, b) = if first.id <= second.id {
                    (first.id, second.id)
                } else {
                    (second.id, first.id)
                };
                pairs.push(DuplicatePair {
                    first: a,
                    second: b,
                    strength,
                    reasons,
                });
            }
        }
    }
    pairs.sort_by_key(|p| (p.strength, p.first, p.second));
    pairs
}

fn compare_metadata(a: &Metadata, b: &Metadata) -> Option<(MatchStrength, Vec<MatchReason>)> {
    let mut reasons = Vec::new();

    if eq_opt(
        normalize_doi(a.identifiers.doi.as_deref()),
        normalize_doi(b.identifiers.doi.as_deref()),
    ) {
        reasons.push(MatchReason::Doi);
    }
    if eq_opt(
        normalize_isbn(a.identifiers.isbn.as_deref()),
        normalize_isbn(b.identifiers.isbn.as_deref()),
    ) {
        reasons.push(MatchReason::Isbn);
    }
    if eq_opt(
        normalize_arxiv(a.identifiers.arxiv.as_deref()),
        normalize_arxiv(b.identifiers.arxiv.as_deref()),
    ) {
        reasons.push(MatchReason::Arxiv);
    }
    if eq_opt(
        normalize_simple_id(a.identifiers.zbmath.as_deref()),
        normalize_simple_id(b.identifiers.zbmath.as_deref()),
    ) {
        reasons.push(MatchReason::Zbmath);
    }
    if eq_opt(
        normalize_simple_id(a.identifiers.cairn.as_deref()),
        normalize_simple_id(b.identifiers.cairn.as_deref()),
    ) {
        reasons.push(MatchReason::Cairn);
    }
    if eq_opt(
        normalize_simple_id(a.identifiers.hal.as_deref()),
        normalize_simple_id(b.identifiers.hal.as_deref()),
    ) {
        reasons.push(MatchReason::Hal);
    }

    if !reasons.is_empty() {
        return Some((MatchStrength::ExactIdentifier, reasons));
    }

    if matches_title_author_year(a, b) {
        return Some((
            MatchStrength::ProbableMetadata,
            vec![MatchReason::TitleAuthorYear],
        ));
    }

    None
}

fn matches_title_author_year(a: &Metadata, b: &Metadata) -> bool {
    let (Some(year_a), Some(year_b)) = (a.date.map(|d| d.year), b.date.map(|d| d.year)) else {
        return false;
    };
    if year_a != year_b {
        return false;
    }
    let (Some(title_a), Some(title_b)) = (a.title.as_deref(), b.title.as_deref()) else {
        return false;
    };
    let norm_a = normalize_text(title_a);
    let norm_b = normalize_text(title_b);
    if norm_a.is_empty()
        || norm_b.is_empty()
        || normalized_damerau_levenshtein(&norm_a, &norm_b) < MIN_TITLE_SIMILARITY
    {
        return false;
    }

    let authors_a: BTreeSet<String> = a
        .authors
        .iter()
        .map(|p| normalize_text(&p.family))
        .filter(|s| !s.is_empty())
        .collect();
    if authors_a.is_empty() {
        return false;
    }
    b.authors
        .iter()
        .map(|p| normalize_text(&p.family))
        .filter(|s| !s.is_empty())
        .any(|family| {
            authors_a
                .iter()
                .any(|known| jaro_winkler(known, &family) >= MIN_AUTHOR_SIMILARITY)
        })
}

fn eq_opt(a: Option<String>, b: Option<String>) -> bool {
    matches!((a, b), (Some(x), Some(y)) if x == y)
}

pub(crate) fn normalize_doi(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    let s = s
        .strip_prefix("https://doi.org/")
        .or_else(|| s.strip_prefix("http://doi.org/"))
        .or_else(|| s.strip_prefix("https://dx.doi.org/"))
        .or_else(|| s.strip_prefix("http://dx.doi.org/"))
        .or_else(|| s.strip_prefix("doi:"))
        .or_else(|| s.strip_prefix("DOI:"))
        .unwrap_or(s)
        .trim();
    (!s.is_empty()).then(|| s.to_ascii_lowercase())
}

pub(crate) fn normalize_isbn(raw: Option<&str>) -> Option<String> {
    let cleaned: String = raw?
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, 'x' | 'X'))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (cleaned.len() == 10 || cleaned.len() == 13).then_some(cleaned)
}

pub(crate) fn normalize_arxiv(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    let s = s
        .strip_prefix("arXiv:")
        .or_else(|| s.strip_prefix("arxiv:"))
        .unwrap_or(s)
        .trim()
        .to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    // Strip trailing version suffix such as `v2` when preceded by digits.
    let without_version = if let Some((base, ver)) = s.rsplit_once('v') {
        if !base.is_empty()
            && !ver.is_empty()
            && ver.bytes().all(|b| b.is_ascii_digit())
            && base.bytes().last().is_some_and(|b| b.is_ascii_digit())
        {
            base
        } else {
            &s
        }
    } else {
        &s
    };
    Some(without_version.to_string())
}

fn normalize_simple_id(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    (!s.is_empty()).then(|| s.to_ascii_lowercase())
}

/// Fold diacritics, non-breaking spaces, and punctuation for fuzzy comparison.
pub(crate) fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for ch in input.nfd() {
        if unicode_normalization::char::is_combining_mark(ch) {
            continue;
        }
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}
