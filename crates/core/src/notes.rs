//! Read and write the v1 per-app notes store.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tempfile::NamedTempFile;
use ts_rs::TS;
use xenode_ease_pycompat::text::{is_printable, lower, strip};

use crate::{AppError, ErrorCode};

pub const FILE_NAME: &str = "app-notes.json";
const MAX_APPS: usize = 10;
const MAX_LINES: usize = 5;
const MAX_CHARS: usize = 200;
const MAX_APP_NAME: usize = 256;

type Notes = IndexMap<String, Vec<String>>;

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
pub struct AppNotes {
    pub app: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum NotesChange {
    Add { app: String, text: String },
    Remove { app: String },
    Clear,
}

#[derive(Serialize)]
struct NotesFile<'a> {
    version: u32,
    apps: &'a Notes,
}

#[derive(Clone)]
pub struct NotesStore {
    directory: PathBuf,
    legacy_file: Option<PathBuf>,
}

fn storage(context: &str, error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Storage, format!("{context}: {error}"))
}

pub fn app_key(name: &str) -> String {
    let key = lower(strip(name));
    let key = key.strip_suffix(".app").unwrap_or(&key);
    let key = key.strip_suffix(".exe").unwrap_or(key);
    strip(key).to_owned()
}

fn check_app(name: &str) -> Result<&str, AppError> {
    let name = strip(name);
    if app_key(name).is_empty() {
        return Err(AppError::new(ErrorCode::InvalidInput, "app name is empty"));
    }
    if !is_printable(name) || name.chars().count() > MAX_APP_NAME {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            format!("app name must be printable and at most {MAX_APP_NAME} characters"),
        ));
    }
    Ok(name)
}

fn check_line(line: &str) -> Result<&str, AppError> {
    let line = strip(line);
    let error = if line.is_empty() {
        "note is empty".into()
    } else if !is_printable(line) {
        "a note is one line of plain text".into()
    } else if line.chars().count() > MAX_CHARS {
        format!("a note is at most {MAX_CHARS} characters")
    } else {
        return Ok(line);
    };
    Err(AppError::new(ErrorCode::InvalidInput, error))
}

fn read_file(path: &Path) -> Result<Notes, AppError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Notes::new()),
        Err(error) => return Err(storage("Cannot read per-app notes", error)),
    };
    let data: Value =
        serde_json::from_str(&text).map_err(|error| storage("Cannot read per-app notes", error))?;
    let apps = data
        .get("apps")
        .and_then(Value::as_object)
        .ok_or_else(|| storage("Cannot read per-app notes", "no apps table"))?;
    if data
        .get("version")
        .is_some_and(|version| version.as_i64() != Some(1))
    {
        return Err(storage(
            "Cannot read per-app notes",
            "unsupported app-notes version",
        ));
    }
    let mut notes = Notes::new();
    for (name, lines) in apps {
        if notes.len() == MAX_APPS {
            break;
        }
        let (Ok(name), Some(lines)) = (check_app(name), lines.as_array()) else {
            continue;
        };
        let kept: Vec<String> = lines
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|line| check_line(line).ok())
            .take(MAX_LINES)
            .map(str::to_owned)
            .collect();
        if !kept.is_empty() {
            notes.insert(name.to_owned(), kept);
        }
    }
    Ok(notes)
}

fn retry_sharing<T>(mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for delay in [1, 4, 16, 32, 64] {
        match action() {
            Err(error) if cfg!(windows) && matches!(error.raw_os_error(), Some(5 | 32)) => {
                thread::sleep(Duration::from_millis(delay));
            }
            result => return result,
        }
    }
    action()
}

impl NotesStore {
    pub fn new(directory: PathBuf, legacy_file: Option<PathBuf>) -> Self {
        Self {
            directory,
            legacy_file,
        }
    }

    pub fn list(&self) -> Result<Vec<AppNotes>, AppError> {
        self.read().map(|notes| {
            notes
                .into_iter()
                .map(|(app, lines)| AppNotes { app, lines })
                .collect()
        })
    }

    pub fn for_app(&self, name: &str) -> Option<AppNotes> {
        let key = app_key(name);
        self.read()
            .ok()?
            .into_iter()
            .find_map(|(app, lines)| (app_key(&app) == key).then_some(AppNotes { app, lines }))
    }

    pub fn change(&self, change: NotesChange) -> Result<Vec<AppNotes>, AppError> {
        match change {
            NotesChange::Add { app, text } => {
                self.add(&app, &text)?;
            }
            NotesChange::Remove { app } => {
                self.remove(&app)?;
            }
            NotesChange::Clear => self.clear()?,
        }
        self.list()
    }

    pub fn add(&self, app: &str, line: &str) -> Result<AppNotes, AppError> {
        let app = check_app(app)?;
        let line = check_line(line)?;
        let _lock = self.lock()?;
        self.import_locked()?;
        let mut notes = read_file(&self.path())?;
        let key = app_key(app);
        let stored = notes.keys().find(|name| app_key(name) == key).cloned();
        if stored.is_none() && notes.len() >= MAX_APPS {
            return Err(AppError::new(
                ErrorCode::Conflict,
                format!("notes are kept for at most {MAX_APPS} apps; remove one first"),
            ));
        }
        let app = stored.unwrap_or_else(|| app.to_owned());
        let lines = notes.entry(app.clone()).or_default();
        if lines.iter().any(|entry| entry == line) {
            return Err(AppError::new(
                ErrorCode::Conflict,
                format!("{app} already has that note"),
            ));
        }
        if lines.len() >= MAX_LINES {
            return Err(AppError::new(
                ErrorCode::Conflict,
                format!("{app} already has {MAX_LINES} notes; remove some first"),
            ));
        }
        lines.push(line.to_owned());
        let result = AppNotes {
            app,
            lines: lines.clone(),
        };
        self.write(&notes)?;
        Ok(result)
    }

    pub fn remove(&self, app: &str) -> Result<Option<String>, AppError> {
        let key = app_key(app);
        if key.is_empty() {
            return Ok(None);
        }
        let _lock = self.lock()?;
        self.import_locked()?;
        let mut notes = read_file(&self.path())?;
        let stored = notes.keys().find(|name| app_key(name) == key).cloned();
        if let Some(name) = &stored {
            notes.shift_remove(name);
            self.write(&notes)?;
        }
        Ok(stored)
    }

    pub fn clear(&self) -> Result<(), AppError> {
        let _lock = self.lock()?;
        self.import_locked()?;
        self.delete_file()
    }

    fn path(&self) -> PathBuf {
        self.directory.join(FILE_NAME)
    }

    fn read(&self) -> Result<Notes, AppError> {
        if self.legacy_file.is_some() && !self.import_marker().is_file() {
            let _lock = self.lock()?;
            self.import_locked()?;
        }
        read_file(&self.path())
    }

    fn import_marker(&self) -> PathBuf {
        self.directory.join(".note-imported")
    }

    fn import_locked(&self) -> Result<(), AppError> {
        let Some(source) = &self.legacy_file else {
            return Ok(());
        };
        if self.import_marker().is_file() {
            return Ok(());
        }
        if !self.path().exists() && source.is_file() {
            let mut source =
                File::open(source).map_err(|error| storage("Cannot open legacy notes", error))?;
            let mut temp = NamedTempFile::new_in(&self.directory)
                .map_err(|error| storage("Cannot create notes import", error))?;
            io::copy(&mut source, &mut temp)
                .map_err(|error| storage("Cannot copy legacy notes", error))?;
            read_file(temp.path())?;
            match temp.persist_noclobber(self.path()) {
                Ok(_) => {}
                Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(storage("Cannot import legacy notes", error.error)),
            }
        }
        File::create(self.import_marker())
            .map_err(|error| storage("Cannot record notes import", error))?;
        Ok(())
    }

    fn lock(&self) -> Result<File, AppError> {
        fs::create_dir_all(&self.directory)
            .map_err(|error| storage("Cannot create the app-data folder", error))?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.directory.join("app-notes.json.lock"))
            .map_err(|error| storage("Cannot open notes lock", error))?;
        let deadline = Instant::now() + Duration::from_secs(10);
        let lock_contended = fs2::lock_contended_error().raw_os_error();
        loop {
            match fs2::FileExt::try_lock_exclusive(&lock) {
                Ok(()) => return Ok(lock),
                Err(error)
                    if error.raw_os_error() == lock_contended && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) if error.raw_os_error() == lock_contended => {
                    return Err(AppError::new(
                        ErrorCode::Busy,
                        "another program kept the per-app notes locked; try again",
                    ));
                }
                Err(error) => return Err(storage("Cannot lock per-app notes", error)),
            }
        }
    }

    fn write(&self, notes: &Notes) -> Result<(), AppError> {
        if notes.is_empty() {
            return self.delete_file();
        }
        let mut temp = NamedTempFile::new_in(&self.directory)
            .map_err(|error| storage("Cannot create temporary notes", error))?;
        serde_json::to_writer_pretty(
            &mut temp,
            &NotesFile {
                version: 1,
                apps: notes,
            },
        )
        .map_err(|error| storage("Cannot serialize per-app notes", error))?;
        temp.flush()
            .map_err(|error| storage("Cannot flush per-app notes", error))?;
        let path = temp.into_temp_path();
        retry_sharing(|| {
            // Keep ownership of the temp path across Windows sharing retries.
            fs::rename(&path, self.path())
        })
        .map_err(|error| storage("Cannot replace per-app notes", error))
    }

    fn delete_file(&self) -> Result<(), AppError> {
        match retry_sharing(|| fs::remove_file(self.path())) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(storage("Cannot remove per-app notes", error)),
        }
    }
}
