use fiches_core::{Metadata, MetadataField};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldChoice {
    Global,
    Project,
}

#[derive(Clone, Debug)]
pub struct MergeFieldRow {
    pub field: MetadataField,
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
        formatter: impl Fn(&Metadata, &Metadata) -> Vec<(MetadataField, String, String)>,
    ) -> Self {
        let diffs = formatter(&global_meta, &project_meta);
        let rows = diffs
            .into_iter()
            .map(|(field, global_display, project_display)| {
                let choice = base_meta.and_then(|base| {
                    let g_eq_b = global_meta.field_eq(base, field);
                    let p_eq_b = project_meta.field_eq(base, field);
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
                merged.copy_field_from(&self.project_meta, row.field);
            }
        }
        merged
    }
}

pub fn differing_field_count(a: &Metadata, b: &Metadata) -> usize {
    a.differing_fields(b).len()
}
