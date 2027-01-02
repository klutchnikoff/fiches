use crate::error::{CoreError, Result};
use crate::id::{EntryId, ProjectId};
use crate::model::{Entry, ProjectLink};
use atomic_write_file::AtomicWriteFile;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Storage contract for the personal library.
pub trait LibraryStore {
    /// Optional filesystem root used to resolve relative asset paths
    /// (`pdfs/...`, `notes/...`).
    fn root(&self) -> Option<&Path> {
        None
    }

    fn save_entry(&self, entry: &Entry) -> Result<()>;
    fn load_entry(&self, id: EntryId) -> Result<Entry>;
    fn delete_entry(&self, id: EntryId) -> Result<()>;
    fn list_entries(&self) -> Result<Vec<Entry>>;

    fn save_project(&self, project: &ProjectLink) -> Result<()>;
    fn load_project(&self, id: ProjectId) -> Result<ProjectLink>;
    fn delete_project(&self, id: ProjectId) -> Result<()>;
    fn list_projects(&self) -> Result<Vec<ProjectLink>>;

    fn relink_project(&self, id: ProjectId, new_bib_path: PathBuf) -> Result<ProjectLink> {
        let mut project = self.load_project(id)?;
        project.relink(new_bib_path);
        self.save_project(&project)?;
        Ok(project)
    }
}

/// File-backed JSON store using atomic writes.
///
/// Layout:
/// - `<root>/entries/<entry-id>.json`
/// - `<root>/projects/<project-id>.json`
#[derive(Clone, Debug)]
pub struct FsStore {
    root: PathBuf,
}

impl FsStore {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let store = Self { root: root.into() };
        create_dir(&store.entries_dir())?;
        create_dir(&store.projects_dir())?;
        Ok(store)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn entries_dir(&self) -> PathBuf {
        self.root.join("entries")
    }

    fn projects_dir(&self) -> PathBuf {
        self.root.join("projects")
    }

    fn entry_path(&self, id: EntryId) -> PathBuf {
        self.entries_dir().join(format!("{id}.json"))
    }

    fn project_path(&self, id: ProjectId) -> PathBuf {
        self.projects_dir().join(format!("{id}.json"))
    }
}

impl LibraryStore for FsStore {
    fn root(&self) -> Option<&Path> {
        Some(&self.root)
    }

    fn save_entry(&self, entry: &Entry) -> Result<()> {
        write_json_atomic(&self.entry_path(entry.id), entry)
    }

    fn load_entry(&self, id: EntryId) -> Result<Entry> {
        let path = self.entry_path(id);
        if !path.exists() {
            return Err(CoreError::EntryNotFound(id));
        }
        read_json(&path)
    }

    fn delete_entry(&self, id: EntryId) -> Result<()> {
        let path = self.entry_path(id);
        if !path.exists() {
            return Err(CoreError::EntryNotFound(id));
        }
        fs::remove_file(&path).map_err(|source| CoreError::Io { path, source })
    }

    fn list_entries(&self) -> Result<Vec<Entry>> {
        let mut entries: Vec<Entry> = read_all_json(&self.entries_dir())?;
        entries.sort_by_key(|e| e.id);
        Ok(entries)
    }

    fn save_project(&self, project: &ProjectLink) -> Result<()> {
        write_json_atomic(&self.project_path(project.id), project)
    }

    fn load_project(&self, id: ProjectId) -> Result<ProjectLink> {
        let path = self.project_path(id);
        if !path.exists() {
            return Err(CoreError::ProjectNotFound(id));
        }
        read_json(&path)
    }

    fn delete_project(&self, id: ProjectId) -> Result<()> {
        let path = self.project_path(id);
        if !path.exists() {
            return Err(CoreError::ProjectNotFound(id));
        }
        fs::remove_file(&path).map_err(|source| CoreError::Io { path, source })
    }

    fn list_projects(&self) -> Result<Vec<ProjectLink>> {
        let mut projects: Vec<ProjectLink> = read_all_json(&self.projects_dir())?;
        projects.sort_by_key(|p| p.id);
        Ok(projects)
    }
}

fn create_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|source| CoreError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    let mut file = AtomicWriteFile::options()
        .open(path)
        .map_err(|source| CoreError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.write_all(&bytes).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    file.write_all(b"\n").map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    file.commit().map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|source| CoreError::Json {
        path: path.to_path_buf(),
        source,
    })
}

fn read_all_json<T: DeserializeOwned>(dir: &Path) -> Result<Vec<T>> {
    let mut items = Vec::new();
    let read_dir = fs::read_dir(dir).map_err(|source| CoreError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    for entry in read_dir {
        let entry = entry.map_err(|source| CoreError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            items.push(read_json(&path)?);
        }
    }
    Ok(items)
}
