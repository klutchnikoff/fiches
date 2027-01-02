use fiches_core::{DoctorReport, Entry, EntryId, LibraryStore, ProjectLink, Result, run_doctor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Library,
    Projects,
    Doctor,
}

impl Tab {
    pub fn index(self) -> usize {
        match self {
            Self::Library => 0,
            Self::Projects => 1,
            Self::Doctor => 2,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Library => Self::Projects,
            Self::Projects => Self::Doctor,
            Self::Doctor => Self::Library,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Library => Self::Doctor,
            Self::Projects => Self::Library,
            Self::Doctor => Self::Projects,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Quit,
    NextTab,
    PrevTab,
    MoveDown,
    MoveUp,
}

pub struct App {
    pub tab: Tab,
    pub entries: Vec<Entry>,
    pub projects: Vec<ProjectLink>,
    pub doctor: DoctorReport,
    pub selected_entry: usize,
    pub selected_project: usize,
    pub should_quit: bool,
}

impl App {
    pub fn load(store: &dyn LibraryStore) -> Result<Self> {
        let entries = store.list_entries()?;
        let projects = store.list_projects()?;
        let doctor = run_doctor(store)?;
        Ok(Self::from_data(entries, projects, doctor))
    }

    pub fn from_data(
        entries: Vec<Entry>,
        projects: Vec<ProjectLink>,
        doctor: DoctorReport,
    ) -> Self {
        Self {
            tab: Tab::Library,
            entries,
            projects,
            doctor,
            selected_entry: 0,
            selected_project: 0,
            should_quit: false,
        }
    }

    pub fn update(&mut self, action: Action) {
        match action {
            Action::Quit => self.should_quit = true,
            Action::NextTab => self.tab = self.tab.next(),
            Action::PrevTab => self.tab = self.tab.prev(),
            Action::MoveDown => self.move_selection(1),
            Action::MoveUp => self.move_selection(-1),
        }
    }

    fn move_selection(&mut self, delta: isize) {
        match self.tab {
            Tab::Library => {
                self.selected_entry = shift(self.selected_entry, self.entries.len(), delta);
            }
            Tab::Projects => {
                self.selected_project = shift(self.selected_project, self.projects.len(), delta);
            }
            Tab::Doctor => {}
        }
    }

    pub fn current_entry(&self) -> Option<&Entry> {
        self.entries.get(self.selected_entry)
    }

    pub fn current_project(&self) -> Option<&ProjectLink> {
        self.projects.get(self.selected_project)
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

fn shift(current: usize, len: usize, delta: isize) -> usize {
    if len == 0 {
        return 0;
    }
    let next = current as isize + delta;
    next.clamp(0, (len - 1) as isize) as usize
}
