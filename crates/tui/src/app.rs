use crate::merge::{FieldChoice, FieldMergeView};
use crate::theme::{Theme, ThemeId};
use fiches_core::{
    DoctorReport, DuplicateMatch, Entry, EntryId, LibraryStore, Metadata, ProjectId, ProjectLink,
    Result, SyncAction, SyncItem, SyncPlan, SyncSummary, find_matches, parse_bib, plan_sync,
    run_doctor,
};
use fiches_i18n::{LanguageChoice, language_choice as current_language_choice, set_language};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Library,
    Projects,
    Acquire,
    Doctor,
}

impl Tab {
    pub fn index(self) -> usize {
        match self {
            Self::Library => 0,
            Self::Projects => 1,
            Self::Acquire => 2,
            Self::Doctor => 3,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Library => Self::Projects,
            Self::Projects => Self::Acquire,
            Self::Acquire => Self::Doctor,
            Self::Doctor => Self::Library,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Library => Self::Doctor,
            Self::Projects => Self::Library,
            Self::Acquire => Self::Projects,
            Self::Doctor => Self::Acquire,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AcquiredCandidate {
    pub provider_label: String,
    pub metadata: Metadata,
    pub duplicates: Vec<DuplicateMatch>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AcquireNotice {
    #[default]
    Idle,
    Loading,
    Added,
    DuplicateRefused,
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StagedDecision {
    UseProjectToGlobal,
    UseGlobalToProject,
    Merge,
    Ignore,
    UnresolvedConflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncNotice {
    None,
    Applied,
    ConflictRefused,
    Error(String),
}

#[derive(Clone, Debug)]
pub struct SyncView {
    pub project_id: ProjectId,
    pub project_name: String,
    pub bib_source: String,
    pub plan: SyncPlan,
    pub decisions: BTreeMap<String, StagedDecision>,
    pub custom_merges: BTreeMap<String, Metadata>,
    pub selected: usize,
    pub notice: SyncNotice,
}

impl SyncView {
    pub fn from_plan(
        project_id: ProjectId,
        project_name: String,
        bib_source: String,
        plan: SyncPlan,
    ) -> Self {
        let mut decisions = BTreeMap::new();
        for item in &plan.items {
            let decision = match &item.action {
                SyncAction::PullFromProject { .. } => Some(StagedDecision::UseProjectToGlobal),
                SyncAction::PushToProject { .. } => Some(StagedDecision::UseGlobalToProject),
                SyncAction::Merged { .. } => Some(StagedDecision::Merge),
                SyncAction::Conflict { .. } => Some(StagedDecision::UnresolvedConflict),
                SyncAction::Unchanged { .. }
                | SyncAction::NewInProject { .. }
                | SyncAction::MissingFromProject { .. }
                | SyncAction::MissingFromLibrary { .. } => None,
            };
            if let Some(decision) = decision {
                decisions.insert(item.citekey.clone(), decision);
            }
        }
        Self {
            project_id,
            project_name,
            bib_source,
            plan,
            decisions,
            custom_merges: BTreeMap::new(),
            selected: 0,
            notice: SyncNotice::None,
        }
    }

    pub fn visible_items(&self) -> Vec<&SyncItem> {
        self.plan
            .items
            .iter()
            .filter(|item| !matches!(item.action, SyncAction::Unchanged { .. }))
            .collect()
    }

    pub fn current_item(&self) -> Option<&SyncItem> {
        self.visible_items().get(self.selected).copied()
    }

    pub fn has_unresolved_conflicts(&self) -> bool {
        self.decisions
            .values()
            .any(|d| *d == StagedDecision::UnresolvedConflict)
    }

    pub fn stage_current(&mut self, decision: StagedDecision) {
        let Some(key) = self.current_item().map(|i| i.citekey.clone()) else {
            return;
        };
        if let std::collections::btree_map::Entry::Occupied(mut entry) = self.decisions.entry(key) {
            entry.insert(decision);
            self.notice = SyncNotice::None;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Help,
    Preferences,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Quit,
    NextTab,
    PrevTab,
    MoveDown,
    MoveUp,
    StartSearch,
    SearchInput(char),
    SearchBackspace,
    ConfirmSearch,
    ClearSearch,
    OpenAcquire,
    FocusAcquireInput,
    AcquireInput(char),
    AcquireBackspace,
    AcquireDelete,
    AcquireCursorLeft,
    AcquireCursorRight,
    AcquireCursorHome,
    AcquireCursorEnd,
    AcquireCancelInput,
    SubmitAcquire,
    AddSelectedCandidate,
    InspectProjectSync,
    ApplySync,
    StageGlobalToProject,
    StageProjectToGlobal,
    StageIgnore,
    OpenFieldMerge,
    MergePickGlobal,
    MergePickProject,
    MergeConfirm,
    MergeCancel,
    CloseSync,
    ToggleHelp,
    TogglePreferences,
    CloseOverlay,
    OverlayNextValue,
    OverlayPrevValue,
    OpenPdf,
    OpenNote,
    StartAttachPdf,
    PdfInput(char),
    PdfBackspace,
    PdfDelete,
    PdfCursorLeft,
    PdfCursorRight,
    PdfCursorHome,
    PdfCursorEnd,
    PdfTabComplete,
    PdfSelectNext,
    PdfSelectPrev,
    PdfCancelInput,
    SubmitAttachPdf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectStatus {
    Missing,
    ParseError(String),
    Summary {
        summary: SyncSummary,
        possible_duplicates: usize,
    },
}

impl ProjectStatus {
    pub fn pending_changes(summary: &SyncSummary) -> usize {
        summary.merged
            + summary.pull_from_project
            + summary.push_to_project
            + summary.new_in_project
            + summary.missing_from_project
            + summary.missing_from_library
    }
}

pub struct App {
    pub tab: Tab,
    pub entries: Vec<Entry>,
    pub projects: Vec<ProjectLink>,
    pub project_statuses: BTreeMap<ProjectId, ProjectStatus>,
    pub doctor: DoctorReport,
    pub selected_entry: usize,
    pub selected_project: usize,
    pub search_query: String,
    pub searching: bool,
    pub acquire_query: String,
    pub acquire_cursor: usize,
    pub acquire_editing: bool,
    pub acquire_results: Vec<AcquiredCandidate>,
    pub selected_candidate: usize,
    pub acquire_notice: AcquireNotice,
    pub sync_view: Option<SyncView>,
    pub merge_view: Option<FieldMergeView>,
    pub overlay: Option<Overlay>,
    pub prefs_selected: usize,
    pub theme_id: ThemeId,
    pub language_choice: LanguageChoice,
    pub pdf_editing: bool,
    pub pdf_input: String,
    pub pdf_cursor: usize,
    pub pdf_completions: Vec<String>,
    pub pdf_selected: Option<usize>,
    pub pdf_error: Option<String>,
    pub should_quit: bool,
}

impl App {
    pub fn theme(&self) -> Theme {
        Theme::from_id(self.theme_id)
    }

    pub fn load(store: &dyn LibraryStore) -> Result<Self> {
        let entries = store.list_entries()?;
        let projects = store.list_projects()?;
        let doctor = run_doctor(store)?;
        Ok(Self::from_data(entries, projects, doctor))
    }

    pub fn reload(&mut self, store: &dyn LibraryStore) -> Result<()> {
        self.entries = store.list_entries()?;
        self.projects = store.list_projects()?;
        self.doctor = run_doctor(store)?;
        self.project_statuses = compute_project_statuses(&self.projects, &self.entries);
        self.selected_entry = self
            .selected_entry
            .min(self.filtered_entries().len().saturating_sub(1));
        self.selected_project = self
            .selected_project
            .min(self.projects.len().saturating_sub(1));
        for candidate in &mut self.acquire_results {
            candidate.duplicates = find_matches(&candidate.metadata, &self.entries);
        }
        Ok(())
    }

    pub fn from_data(
        entries: Vec<Entry>,
        projects: Vec<ProjectLink>,
        doctor: DoctorReport,
    ) -> Self {
        let project_statuses = compute_project_statuses(&projects, &entries);
        Self {
            tab: Tab::Library,
            entries,
            projects,
            project_statuses,
            doctor,
            selected_entry: 0,
            selected_project: 0,
            search_query: String::new(),
            searching: false,
            acquire_query: String::new(),
            acquire_cursor: 0,
            acquire_editing: false,
            acquire_results: Vec::new(),
            selected_candidate: 0,
            acquire_notice: AcquireNotice::Idle,
            sync_view: None,
            merge_view: None,
            overlay: None,
            prefs_selected: 0,
            theme_id: ThemeId::default(),
            language_choice: current_language_choice(),
            pdf_editing: false,
            pdf_input: String::new(),
            pdf_cursor: 0,
            pdf_completions: Vec::new(),
            pdf_selected: None,
            pdf_error: None,
            should_quit: false,
        }
    }

    pub fn update(&mut self, action: Action) {
        match action {
            Action::Quit => self.should_quit = true,
            Action::NextTab => {
                self.searching = false;
                self.sync_view = None;
                self.merge_view = None;
                self.tab = self.tab.next();
                self.acquire_editing = self.tab == Tab::Acquire && self.acquire_results.is_empty();
            }
            Action::PrevTab => {
                self.searching = false;
                self.sync_view = None;
                self.merge_view = None;
                self.tab = self.tab.prev();
                self.acquire_editing = self.tab == Tab::Acquire && self.acquire_results.is_empty();
            }
            Action::MoveDown => self.move_selection(1),
            Action::MoveUp => self.move_selection(-1),
            Action::StartSearch => {
                self.acquire_editing = false;
                self.tab = Tab::Library;
                self.searching = true;
            }
            Action::SearchInput(ch) => {
                self.search_query.push(ch);
                self.selected_entry = 0;
            }
            Action::SearchBackspace => {
                self.search_query.pop();
                self.selected_entry = 0;
            }
            Action::ConfirmSearch => {
                self.searching = false;
            }
            Action::ClearSearch => {
                self.searching = false;
                self.search_query.clear();
                self.selected_entry = 0;
            }
            Action::OpenAcquire => {
                self.searching = false;
                self.tab = Tab::Acquire;
                self.acquire_editing = true;
            }
            Action::FocusAcquireInput => {
                self.acquire_editing = true;
                self.acquire_cursor = self.acquire_cursor.min(self.acquire_query.chars().count());
            }
            Action::AcquireInput(ch) => {
                let byte_idx = char_to_byte_index(&self.acquire_query, self.acquire_cursor);
                self.acquire_query.insert(byte_idx, ch);
                self.acquire_cursor += 1;
            }
            Action::AcquireBackspace => {
                if self.acquire_cursor > 0 {
                    self.acquire_cursor -= 1;
                    let byte_idx = char_to_byte_index(&self.acquire_query, self.acquire_cursor);
                    self.acquire_query.remove(byte_idx);
                }
            }
            Action::AcquireDelete => {
                let len = self.acquire_query.chars().count();
                if self.acquire_cursor < len {
                    let byte_idx = char_to_byte_index(&self.acquire_query, self.acquire_cursor);
                    self.acquire_query.remove(byte_idx);
                }
            }
            Action::AcquireCursorLeft => {
                self.acquire_cursor = self.acquire_cursor.saturating_sub(1);
            }
            Action::AcquireCursorRight => {
                let len = self.acquire_query.chars().count();
                self.acquire_cursor = (self.acquire_cursor + 1).min(len);
            }
            Action::AcquireCursorHome => {
                self.acquire_cursor = 0;
            }
            Action::AcquireCursorEnd => {
                self.acquire_cursor = self.acquire_query.chars().count();
            }
            Action::AcquireCancelInput => {
                self.acquire_editing = false;
            }
            Action::StageGlobalToProject => {
                if let Some(view) = &mut self.sync_view {
                    if let Some(key) = view.current_item().map(|i| i.citekey.clone()) {
                        view.custom_merges.remove(&key);
                    }
                    view.stage_current(StagedDecision::UseGlobalToProject);
                }
            }
            Action::StageProjectToGlobal => {
                if let Some(view) = &mut self.sync_view {
                    if let Some(key) = view.current_item().map(|i| i.citekey.clone()) {
                        view.custom_merges.remove(&key);
                    }
                    view.stage_current(StagedDecision::UseProjectToGlobal);
                }
            }
            Action::StageIgnore => {
                if let Some(view) = &mut self.sync_view {
                    if let Some(key) = view.current_item().map(|i| i.citekey.clone()) {
                        view.custom_merges.remove(&key);
                    }
                    view.stage_current(StagedDecision::Ignore);
                }
            }
            Action::MergePickGlobal => {
                if let Some(mv) = &mut self.merge_view {
                    mv.set_current_choice(FieldChoice::Global);
                }
            }
            Action::MergePickProject => {
                if let Some(mv) = &mut self.merge_view {
                    mv.set_current_choice(FieldChoice::Project);
                }
            }
            Action::MergeConfirm => {
                if let Some(mv) = self.merge_view.as_ref()
                    && mv.is_complete()
                {
                    let merged = mv.build_merged();
                    let citekey = mv.citekey.clone();
                    if let Some(view) = &mut self.sync_view {
                        view.custom_merges.insert(citekey.clone(), merged);
                        view.decisions.insert(citekey, StagedDecision::Merge);
                        view.notice = SyncNotice::None;
                    }
                    self.merge_view = None;
                }
            }
            Action::MergeCancel => {
                self.merge_view = None;
            }
            Action::CloseSync => {
                self.sync_view = None;
            }
            Action::ToggleHelp => {
                self.overlay = match self.overlay {
                    Some(Overlay::Help) => None,
                    _ => Some(Overlay::Help),
                };
            }
            Action::TogglePreferences => {
                self.overlay = match self.overlay {
                    Some(Overlay::Preferences) => None,
                    _ => Some(Overlay::Preferences),
                };
            }
            Action::CloseOverlay => {
                self.overlay = None;
            }
            Action::OverlayNextValue => self.cycle_preference(true),
            Action::OverlayPrevValue => self.cycle_preference(false),
            Action::StartAttachPdf => {
                if self.current_entry().is_some() {
                    self.pdf_editing = true;
                    self.pdf_input.clear();
                    self.pdf_cursor = 0;
                    self.pdf_completions.clear();
                    self.pdf_selected = None;
                    self.pdf_error = None;
                }
            }
            Action::PdfInput(ch) => {
                let byte_idx = char_to_byte_index(&self.pdf_input, self.pdf_cursor);
                self.pdf_input.insert(byte_idx, ch);
                self.pdf_cursor += 1;
                self.pdf_completions.clear();
                self.pdf_selected = None;
            }
            Action::PdfBackspace => {
                if self.pdf_cursor > 0 {
                    self.pdf_cursor -= 1;
                    let byte_idx = char_to_byte_index(&self.pdf_input, self.pdf_cursor);
                    self.pdf_input.remove(byte_idx);
                    self.pdf_completions.clear();
                    self.pdf_selected = None;
                }
            }
            Action::PdfDelete => {
                let len = self.pdf_input.chars().count();
                if self.pdf_cursor < len {
                    let byte_idx = char_to_byte_index(&self.pdf_input, self.pdf_cursor);
                    self.pdf_input.remove(byte_idx);
                    self.pdf_completions.clear();
                    self.pdf_selected = None;
                }
            }
            Action::PdfCursorLeft => {
                self.pdf_cursor = self.pdf_cursor.saturating_sub(1);
            }
            Action::PdfCursorRight => {
                let len = self.pdf_input.chars().count();
                self.pdf_cursor = (self.pdf_cursor + 1).min(len);
            }
            Action::PdfCursorHome => {
                self.pdf_cursor = 0;
            }
            Action::PdfCursorEnd => {
                self.pdf_cursor = self.pdf_input.chars().count();
            }
            Action::PdfSelectNext => {
                if !self.pdf_completions.is_empty() {
                    self.pdf_selected = Some(match self.pdf_selected {
                        None => 0,
                        Some(i) => (i + 1).min(self.pdf_completions.len() - 1),
                    });
                }
            }
            Action::PdfSelectPrev => {
                if !self.pdf_completions.is_empty() {
                    self.pdf_selected = match self.pdf_selected {
                        Some(0) | None => None,
                        Some(i) => Some(i - 1),
                    };
                }
            }
            Action::PdfTabComplete => {
                if let Some(idx) = self.pdf_selected
                    && let Some(chosen) = self.pdf_completions.get(idx).cloned()
                {
                    let dir = match self.pdf_input.rsplit_once('/') {
                        Some(("", _)) => "/".to_string(),
                        Some((parent, _)) => format!("{parent}/"),
                        None => String::new(),
                    };
                    self.pdf_input = format!("{dir}{chosen}");
                    self.pdf_cursor = self.pdf_input.chars().count();
                    self.pdf_completions.clear();
                    self.pdf_selected = None;
                } else {
                    let (completed, suggestions) =
                        crate::path_complete::complete_pdf_path(&self.pdf_input);
                    self.pdf_input = completed;
                    self.pdf_cursor = self.pdf_input.chars().count();
                    self.pdf_completions = suggestions;
                    self.pdf_selected = None;
                }
                self.pdf_error = None;
            }
            Action::PdfCancelInput => {
                self.pdf_editing = false;
                self.pdf_input.clear();
                self.pdf_cursor = 0;
                self.pdf_completions.clear();
                self.pdf_selected = None;
                self.pdf_error = None;
            }
            Action::SubmitAcquire
            | Action::AddSelectedCandidate
            | Action::InspectProjectSync
            | Action::ApplySync
            | Action::OpenFieldMerge
            | Action::OpenPdf
            | Action::OpenNote
            | Action::SubmitAttachPdf => {
                // Handled by the event loop with side effects (background fetch / store write / external app).
            }
        }
    }

    fn cycle_preference(&mut self, forward: bool) {
        if self.overlay != Some(Overlay::Preferences) {
            return;
        }
        match self.prefs_selected {
            0 => self.theme_id = self.theme_id.toggle(),
            _ => {
                self.language_choice = if forward {
                    self.language_choice.next()
                } else {
                    self.language_choice.prev()
                };
                set_language(self.language_choice);
            }
        }
    }

    pub fn set_acquire_results(&mut self, results: Vec<AcquiredCandidate>, issues: Vec<String>) {
        self.acquire_results = results;
        self.selected_candidate = 0;
        if let Some(first_issue) = issues.into_iter().next() {
            self.acquire_notice = AcquireNotice::Error(first_issue);
        } else {
            self.acquire_notice = AcquireNotice::Idle;
        }
    }

    fn move_selection(&mut self, delta: isize) {
        if self.overlay == Some(Overlay::Preferences) {
            self.prefs_selected = shift(self.prefs_selected, 2, delta);
            return;
        }
        if self.overlay == Some(Overlay::Help) {
            return;
        }
        if let Some(mv) = &mut self.merge_view {
            mv.move_selection(delta);
            return;
        }
        match self.tab {
            Tab::Library => {
                let len = self.filtered_entries().len();
                self.selected_entry = shift(self.selected_entry, len, delta);
            }
            Tab::Projects => {
                if let Some(view) = &mut self.sync_view {
                    let len = view.visible_items().len();
                    view.selected = shift(view.selected, len, delta);
                } else {
                    self.selected_project =
                        shift(self.selected_project, self.projects.len(), delta);
                }
            }
            Tab::Acquire => {
                self.selected_candidate =
                    shift(self.selected_candidate, self.acquire_results.len(), delta);
            }
            Tab::Doctor => {}
        }
    }

    pub fn filtered_entries(&self) -> Vec<&Entry> {
        let needle = self.search_query.trim().to_lowercase();
        if needle.is_empty() {
            return self.entries.iter().collect();
        }
        self.entries
            .iter()
            .filter(|entry| self.entry_matches(entry, &needle))
            .collect()
    }

    fn entry_matches(&self, entry: &Entry, needle: &str) -> bool {
        let m = &entry.metadata;
        if m.title
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains(needle))
        {
            return true;
        }
        if m.authors
            .iter()
            .any(|a| a.display_name().to_lowercase().contains(needle))
        {
            return true;
        }
        if m.date.is_some_and(|d| d.to_string().contains(needle)) {
            return true;
        }
        if m.identifiers
            .doi
            .as_deref()
            .is_some_and(|d| d.to_lowercase().contains(needle))
        {
            return true;
        }
        self.projects_for_entry(entry.id).iter().any(|(p, key)| {
            p.name.to_lowercase().contains(needle) || key.to_lowercase().contains(needle)
        })
    }

    /// Focus the Projects tab on the linked project matching `cwd` (or its
    /// enclosing Git repository), if any. Never links new files silently.
    pub fn focus_project_for_cwd(&mut self, cwd: &Path) {
        if let Some(index) = detect_project_for_cwd(&self.projects, cwd) {
            self.selected_project = index;
            self.tab = Tab::Projects;
        }
    }

    pub fn current_entry(&self) -> Option<&Entry> {
        self.filtered_entries().get(self.selected_entry).copied()
    }

    pub fn current_project(&self) -> Option<&ProjectLink> {
        self.projects.get(self.selected_project)
    }

    pub fn current_candidate(&self) -> Option<&AcquiredCandidate> {
        self.acquire_results.get(self.selected_candidate)
    }

    /// Return all linked projects referencing `entry_id`, paired with each
    /// project's local `citekey`.
    pub fn projects_for_entry(&self, entry_id: EntryId) -> Vec<(&ProjectLink, &str)> {
        let mut matches = Vec::new();
        for project in &self.projects {
            for (citekey, link) in &project.mappings {
                if link.entry_id == entry_id {
                    matches.push((project, citekey.as_str()));
                }
            }
        }
        matches
    }
}

fn compute_project_statuses(
    projects: &[ProjectLink],
    entries: &[Entry],
) -> BTreeMap<ProjectId, ProjectStatus> {
    let mut statuses = BTreeMap::new();
    for project in projects {
        let status = if !project.bib_path.exists() {
            ProjectStatus::Missing
        } else {
            match fs::read_to_string(&project.bib_path)
                .map_err(|e| e.to_string())
                .and_then(|source| parse_bib(&source).map_err(|e| e.to_string()))
            {
                Ok(bib_records) => {
                    let plan = plan_sync(project, entries, &bib_records);
                    let possible_duplicates = plan
                        .items
                        .iter()
                        .filter(|item| {
                            matches!(
                                &item.action,
                                SyncAction::NewInProject {
                                    suggested_entry_ids,
                                    ..
                                } if !suggested_entry_ids.is_empty()
                            )
                        })
                        .count();
                    ProjectStatus::Summary {
                        summary: plan.summary,
                        possible_duplicates,
                    }
                }
                Err(err) => ProjectStatus::ParseError(err),
            }
        };
        statuses.insert(project.id, status);
    }
    statuses
}

pub(crate) fn detect_project_for_cwd(projects: &[ProjectLink], cwd: &Path) -> Option<usize> {
    let cwd_canon = canonical_or_raw(cwd);
    let root = find_git_root(&cwd_canon).unwrap_or_else(|| cwd_canon.clone());

    let mut best: Option<(bool, usize)> = None;
    for (idx, project) in projects.iter().enumerate() {
        let bib_canon = canonical_or_raw(&project.bib_path);
        if bib_canon.starts_with(&cwd_canon) {
            // Exact subtree match under cwd always wins over sibling dirs in the repo.
            return Some(idx);
        }
        if bib_canon.starts_with(&root) && best.is_none() {
            best = Some((false, idx));
        }
    }
    best.map(|(_, idx)| idx)
}

fn find_git_root(start: &Path) -> Option<PathBuf> {
    let mut current = start;
    loop {
        if current.join(".git").exists() {
            return Some(current.to_path_buf());
        }
        current = current.parent()?;
    }
}

fn canonical_or_raw(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn char_to_byte_index(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map_or(text.len(), |(idx, _)| idx)
}

fn shift(current: usize, len: usize, delta: isize) -> usize {
    if len == 0 {
        return 0;
    }
    let next = current as isize + delta;
    next.clamp(0, (len - 1) as isize) as usize
}
