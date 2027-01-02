use fiches_core::Metadata;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldChoice {
    Global,
    Project,
}

#[derive(Clone, Debug)]
pub struct MergeFieldRow {
    pub field: &'static str,
    pub global_display: String,
    pub project_display: String,
    pub choice: Option<FieldChoice>,
}

#[derive(Clone, Debug)]
pub struct FieldMergeView {
    pub citekey: String,
    pub global_meta: Metadata,
    pub project_meta: Metadata,
    pub rows: Vec<MergeFieldRow>,
    pub selected: usize,
}

impl FieldMergeView {
    pub fn new(
        citekey: String,
        global_meta: Metadata,
        project_meta: Metadata,
        base_meta: Option<&Metadata>,
        formatter: impl Fn(&Metadata, &Metadata) -> Vec<(&'static str, String, String)>,
    ) -> Self {
        let diffs = formatter(&global_meta, &project_meta);
        let rows = diffs
            .into_iter()
            .map(|(field, global_display, project_display)| {
                let choice = base_meta.and_then(|base| {
                    let g_eq_b = field_eq(&global_meta, base, field);
                    let p_eq_b = field_eq(&project_meta, base, field);
                    if p_eq_b && !g_eq_b {
                        Some(FieldChoice::Global)
                    } else if g_eq_b && !p_eq_b {
                        Some(FieldChoice::Project)
                    } else {
                        None
                    }
                });
                MergeFieldRow {
                    field,
                    global_display,
                    project_display,
                    choice,
                }
            })
            .collect();
        Self {
            citekey,
            global_meta,
            project_meta,
            rows,
            selected: 0,
        }
    }

    pub fn set_current_choice(&mut self, choice: FieldChoice) {
        if let Some(row) = self.rows.get_mut(self.selected) {
            row.choice = Some(choice);
        }
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.rows.is_empty() {
            self.selected = 0;
            return;
        }
        let next = self.selected as isize + delta;
        self.selected = next.clamp(0, (self.rows.len() - 1) as isize) as usize;
    }

    pub fn is_complete(&self) -> bool {
        self.rows.iter().all(|r| r.choice.is_some())
    }

    pub fn build_merged(&self) -> Metadata {
        let mut merged = self.global_meta.clone();
        for row in &self.rows {
            if row.choice == Some(FieldChoice::Project) {
                copy_field(&mut merged, &self.project_meta, row.field);
            }
        }
        merged
    }
}

pub fn differing_field_count(a: &Metadata, b: &Metadata) -> usize {
    let mut count = 0;
    macro_rules! check {
        ($field:ident) => {
            if a.$field != b.$field {
                count += 1;
            }
        };
    }
    check!(entry_type);
    check!(title);
    check!(authors);
    check!(editors);
    check!(date);
    check!(container);
    check!(publisher);
    check!(page_range);
    check!(volume);
    check!(issue);
    check!(edition);
    check!(version);
    check!(language);
    check!(url);
    check!(identifiers);
    count
}

fn field_eq(a: &Metadata, b: &Metadata, field: &str) -> bool {
    match field {
        "entry_type" => a.entry_type == b.entry_type,
        "title" => a.title == b.title,
        "authors" => a.authors == b.authors,
        "editors" => a.editors == b.editors,
        "date" => a.date == b.date,
        "container" => a.container == b.container,
        "publisher" => a.publisher == b.publisher,
        "page_range" => a.page_range == b.page_range,
        "volume" => a.volume == b.volume,
        "issue" => a.issue == b.issue,
        "edition" => a.edition == b.edition,
        "version" => a.version == b.version,
        "language" => a.language == b.language,
        "url" => a.url == b.url,
        "identifiers" => a.identifiers == b.identifiers,
        _ => true,
    }
}

fn copy_field(target: &mut Metadata, source: &Metadata, field: &str) {
    match field {
        "entry_type" => target.entry_type = source.entry_type,
        "title" => target.title = source.title.clone(),
        "authors" => target.authors = source.authors.clone(),
        "editors" => target.editors = source.editors.clone(),
        "date" => target.date = source.date,
        "container" => target.container = source.container.clone(),
        "publisher" => target.publisher = source.publisher.clone(),
        "page_range" => target.page_range = source.page_range.clone(),
        "volume" => target.volume = source.volume.clone(),
        "issue" => target.issue = source.issue.clone(),
        "edition" => target.edition = source.edition.clone(),
        "version" => target.version = source.version.clone(),
        "language" => target.language = source.language.clone(),
        "url" => target.url = source.url.clone(),
        "identifiers" => target.identifiers = source.identifiers.clone(),
        _ => {}
    }
}
