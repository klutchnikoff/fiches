use std::fs;
use std::path::{Path, PathBuf};

/// Shell-style Tab completion for filesystem paths targeting PDFs and directories.
///
/// Returns `(completed_input, matching_display_names)`.
pub fn complete_pdf_path(input: &str) -> (String, Vec<String>) {
    let trimmed = input.trim_start();
    let (expanded_prefix, display_dir) = expand_and_split(trimmed);

    let (dir, name_prefix) = match expanded_prefix.rsplit_once('/') {
        Some((parent, prefix)) => {
            let dir = if parent.is_empty() {
                PathBuf::from("/")
            } else {
                PathBuf::from(parent)
            };
            (dir, prefix)
        }
        None => (PathBuf::from("."), expanded_prefix.as_str()),
    };

    let Ok(read_dir) = fs::read_dir(&dir) else {
        return (input.to_string(), Vec::new());
    };

    let show_hidden = name_prefix.starts_with('.');
    let mut matches: Vec<(String, bool)> = Vec::new();
    for entry in read_dir.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        if !name.starts_with(name_prefix) {
            continue;
        }
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        let is_pdf = entry
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        if is_dir || is_pdf {
            matches.push((name, is_dir));
        }
    }
    matches.sort_by(|a, b| a.0.cmp(&b.0));

    if matches.is_empty() {
        return (input.to_string(), Vec::new());
    }

    if matches.len() == 1 {
        let (name, is_dir) = &matches[0];
        let suffix = if *is_dir { "/" } else { "" };
        let completed = format!("{display_dir}{name}{suffix}");
        return (completed, Vec::new());
    }

    let names: Vec<&str> = matches.iter().map(|(n, _)| n.as_str()).collect();
    let lcp = longest_common_prefix(&names);
    let completed = format!("{display_dir}{lcp}");
    let display_list = matches
        .into_iter()
        .map(|(name, is_dir)| if is_dir { format!("{name}/") } else { name })
        .collect();
    (completed, display_list)
}

fn expand_and_split(input: &str) -> (String, String) {
    let display_dir = match input.rsplit_once('/') {
        Some(("", _)) => "/".to_string(),
        Some((parent, _)) => format!("{parent}/"),
        None => String::new(),
    };
    let expanded = if let Some(rest) = input.strip_prefix("~/")
        && let Some(home) = home::home_dir()
    {
        home.join(rest).to_string_lossy().into_owned()
    } else if input == "~"
        && let Some(home) = home::home_dir()
    {
        home.to_string_lossy().into_owned()
    } else {
        input.to_string()
    };
    // Preserve trailing slash when the user already typed `dir/`.
    let expanded = if input.ends_with('/') && !expanded.ends_with('/') {
        format!("{expanded}/")
    } else {
        expanded
    };
    (expanded, display_dir)
}

fn longest_common_prefix(items: &[&str]) -> String {
    let Some(first) = items.first() else {
        return String::new();
    };
    let mut prefix: Vec<char> = first.chars().collect();
    for item in &items[1..] {
        let other: Vec<char> = item.chars().collect();
        let common = prefix
            .iter()
            .zip(other.iter())
            .take_while(|(a, b)| a == b)
            .count();
        prefix.truncate(common);
    }
    prefix.into_iter().collect()
}

pub fn expand_user_path(raw: &str) -> PathBuf {
    let cleaned = raw
        .trim()
        .trim_matches('\'')
        .trim_matches('"')
        .replace("\\ ", " ");
    if let Some(rest) = cleaned.strip_prefix("~/")
        && let Some(home) = home::home_dir()
    {
        home.join(rest)
    } else {
        Path::new(&cleaned).to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn completes_directories_and_pdf_files_only() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("fiches-complete-{nanos}"));
        fs::create_dir_all(dir.join("papers")).unwrap();
        fs::write(dir.join("paper-alpha.pdf"), b"").unwrap();
        fs::write(dir.join("paper-beta.pdf"), b"").unwrap();
        fs::write(dir.join("paper-notes.txt"), b"").unwrap();

        let prefix = format!("{}/pa", dir.display());
        let (completed, suggestions) = complete_pdf_path(&prefix);
        assert_eq!(completed, format!("{}/paper", dir.display()));
        assert_eq!(
            suggestions,
            vec!["paper-alpha.pdf", "paper-beta.pdf", "papers/"]
        );

        let (dir_done, none) = complete_pdf_path(&format!("{}/papers", dir.display()));
        assert_eq!(dir_done, format!("{}/papers/", dir.display()));
        assert!(none.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
