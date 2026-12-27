use std::path::PathBuf;

use tauri::{Manager, State};
use xenode_desktop_core::{
    AppError, ErrorCode,
    history::{TaskDetail, TaskHistory, TaskRequest, TaskSummary},
    notes::{AppNotes, FILE_NAME, NotesChange, NotesStore},
    preview::{PreviewRequest, PreviewRow, preview},
};

async fn off_thread<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| AppError::new(ErrorCode::Internal, "The operation could not finish."))?
}

#[tauri::command]
async fn preview_commands(request: PreviewRequest) -> Result<Vec<PreviewRow>, AppError> {
    off_thread(move || preview(&request.source)).await
}

#[tauri::command]
async fn list_notes(store: State<'_, NotesStore>) -> Result<Vec<AppNotes>, AppError> {
    let store = store.inner().clone();
    off_thread(move || store.list()).await
}

#[tauri::command]
async fn change_notes(
    store: State<'_, NotesStore>,
    change: NotesChange,
) -> Result<Vec<AppNotes>, AppError> {
    let store = store.inner().clone();
    off_thread(move || store.change(change)).await
}

#[tauri::command]
async fn list_tasks(history: State<'_, TaskHistory>) -> Result<Vec<TaskSummary>, AppError> {
    let history = history.inner().clone();
    off_thread(move || history.recent(100)).await
}

#[tauri::command]
async fn task_detail(
    history: State<'_, TaskHistory>,
    request: TaskRequest,
) -> Result<Option<TaskDetail>, AppError> {
    let history = history.inner().clone();
    off_thread(move || history.detail(request)).await
}

pub fn run() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .setup(|app| {
            let directory = app.path().app_local_data_dir()?;
            let legacy_directory = std::env::var_os("XENODE_EASE_DATA_DIR")
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .or_else(|| {
                    app.path()
                        .home_dir()
                        .ok()
                        .map(|path| path.join(".xenode-ease"))
                });
            let task_directory = legacy_directory.as_ref().unwrap_or(&directory);
            app.manage(TaskHistory::new(
                task_directory.join(xenode_desktop_core::history::FILE_NAME),
            ));
            app.manage(NotesStore::new(
                directory,
                legacy_directory.map(|path| path.join(FILE_NAME)),
            ));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            preview_commands,
            list_notes,
            change_notes,
            list_tasks,
            task_detail
        ])
        .run(tauri::generate_context!())
}
