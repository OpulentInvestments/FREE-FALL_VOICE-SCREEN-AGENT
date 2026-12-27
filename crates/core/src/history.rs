//! Read the existing SQLite task records without upgrading or writing the database.
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{AppError, ErrorCode};

pub const FILE_NAME: &str = "tasks.sqlite";
const MAX_TASKS: u16 = 100;
const MAX_EVENTS: i64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Active,
    Queued,
    Done,
}

#[derive(Debug, Serialize, TS)]
pub struct TaskSummary {
    // SQLite stores an i64. These IDs travel through the webview losslessly.
    pub id: String,
    pub title: String,
    pub status: TaskStatus,
}

#[derive(Debug, Deserialize, TS)]
pub struct TaskRequest {
    pub id: String,
}

#[derive(Debug, Serialize, TS)]
pub struct TaskActivity {
    pub kind: String,
    pub text: String,
    pub created: f64,
}

#[derive(Debug, Serialize, TS)]
pub struct TaskDetail {
    pub task: TaskSummary,
    pub notes: Vec<String>,
    pub events: Vec<TaskActivity>,
}

#[derive(Clone)]
pub struct TaskHistory {
    database: PathBuf,
}

fn store_error(error: impl std::fmt::Display) -> AppError {
    AppError::new(
        ErrorCode::Storage,
        format!("Cannot read task history: {error}"),
    )
}

fn read_task(row: &Row<'_>) -> rusqlite::Result<TaskSummary> {
    let status: String = row.get(2)?;
    let status = match status.as_str() {
        "active" => TaskStatus::Active,
        "queued" => TaskStatus::Queued,
        "done" => TaskStatus::Done,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    Ok(TaskSummary {
        id: row.get::<_, i64>(0)?.to_string(),
        title: row.get(1)?,
        status,
    })
}

impl TaskHistory {
    pub fn new(database: PathBuf) -> Self {
        Self { database }
    }

    fn open(path: &Path) -> Result<Option<Connection>, AppError> {
        match path.metadata() {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(store_error(error)),
        }
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(store_error)?;
        connection
            .busy_timeout(Duration::from_millis(500))
            .map_err(store_error)?;
        Ok(Some(connection))
    }

    pub fn recent(&self, limit: u16) -> Result<Vec<TaskSummary>, AppError> {
        let Some(connection) = Self::open(&self.database)? else {
            return Ok(Vec::new());
        };
        let mut query = connection
            .prepare("SELECT id, title, status FROM tasks ORDER BY id DESC LIMIT ?")
            .map_err(store_error)?;
        let mut records = query
            .query_map([limit.min(MAX_TASKS)], read_task)
            .map_err(store_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(store_error)?;
        records.reverse();
        Ok(records)
    }

    pub fn detail(&self, task: TaskRequest) -> Result<Option<TaskDetail>, AppError> {
        let task_id = task
            .id
            .parse::<i64>()
            .map_err(|_| AppError::new(ErrorCode::InvalidInput, "Invalid task ID."))?;
        let Some(connection) = Self::open(&self.database)? else {
            return Ok(None);
        };
        // Read the list and details from the same SQLite snapshot.
        let snapshot = connection.unchecked_transaction().map_err(store_error)?;
        let Some(task) = snapshot
            .query_row(
                "SELECT id, title, status FROM tasks WHERE id=?",
                [task_id],
                read_task,
            )
            .optional()
            .map_err(store_error)?
        else {
            return Ok(None);
        };
        let mut note_query = snapshot
            .prepare("SELECT text FROM notes WHERE task_id=? ORDER BY id DESC LIMIT 10")
            .map_err(store_error)?;
        let mut notes = note_query
            .query_map([task_id], |row| row.get(0))
            .map_err(store_error)?
            .collect::<rusqlite::Result<Vec<String>>>()
            .map_err(store_error)?;
        notes.reverse();
        let mut event_query = snapshot
            .prepare(
                "SELECT kind, text, created FROM history WHERE task_id=? ORDER BY id DESC LIMIT ?",
            )
            .map_err(store_error)?;
        let mut events = event_query
            .query_map([task_id, MAX_EVENTS], |row| {
                Ok(TaskActivity {
                    kind: row.get(0)?,
                    text: row.get(1)?,
                    created: row.get(2)?,
                })
            })
            .map_err(store_error)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(store_error)?;
        events.reverse();
        Ok(Some(TaskDetail {
            task,
            notes,
            events,
        }))
    }
}
