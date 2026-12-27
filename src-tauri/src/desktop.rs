use std::path::PathBuf;

use tauri::{
    AppHandle, Emitter, Manager, State, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use xenode_desktop_core::{
    AppError, ErrorCode,
    account::{PlanAction, PlanStatus, UsagePeriods},
    generation::{ModelAnswer, ModelProvider, ModelStatus},
    history::{TaskDetail, TaskHistory, TaskRequest, TaskSummary},
    notes::{AppNotes, FILE_NAME, NotesChange, NotesStore},
    preview::{PreviewRequest, PreviewRow, preview},
    voice::{VoiceProvider, VoiceStatus, validate_language},
};

use crate::{
    microphone::Microphone,
    services::{ProviderKey, Services},
};

pub(crate) async fn off_thread<T: Send + 'static>(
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

#[tauri::command]
async fn plan_status(services: State<'_, Services>) -> Result<PlanStatus, AppError> {
    services.plan(None).await
}

#[tauri::command]
async fn plan_action(
    services: State<'_, Services>,
    action: PlanAction,
) -> Result<PlanStatus, AppError> {
    services.plan(Some(action)).await
}

#[tauri::command]
async fn local_usage(services: State<'_, Services>) -> Result<UsagePeriods, AppError> {
    services.usage().await
}

#[tauri::command]
async fn model_status(app: AppHandle) -> Result<ModelStatus, AppError> {
    off_thread(move || Ok(app.state::<Services>().model_status())).await
}

#[tauri::command]
async fn voice_status(app: AppHandle) -> Result<VoiceStatus, AppError> {
    off_thread(move || Ok(app.state::<Services>().voice_status())).await
}

#[tauri::command]
async fn save_provider_key(provider: ProviderKey, key: Option<String>) -> Result<(), AppError> {
    off_thread(move || provider.save(key.as_deref())).await
}

#[tauri::command]
async fn ask_model(
    app: AppHandle,
    services: State<'_, Services>,
    provider: ModelProvider,
    text: String,
    request_id: u32,
) -> Result<ModelAnswer, AppError> {
    services
        .ask(provider, &text, |chunk| {
            let _ = app.emit_to("main", "model-answer", (request_id, chunk));
        })
        .await
}

#[tauri::command]
fn stop_model(services: State<'_, Services>) {
    services.generation.stop();
}

#[tauri::command]
async fn start_voice(app: AppHandle, provider: VoiceProvider) -> Result<(), AppError> {
    let revision = app.state::<Microphone>().reserve()?;
    app.state::<Services>().check_voice(provider).await?;
    off_thread(move || app.state::<Microphone>().start(revision)).await
}

#[tauri::command]
async fn finish_voice(
    app: AppHandle,
    provider: VoiceProvider,
    language: String,
) -> Result<String, AppError> {
    validate_language(provider, &language)?;
    let services = app.state::<Services>();
    services
        .speech
        .run(async {
            let handle = app.clone();
            let samples = off_thread(move || handle.state::<Microphone>().finish()).await?;
            services.transcribe(provider, &language, &samples).await
        })
        .await
}

#[tauri::command]
fn stop_voice(app: AppHandle) {
    app.state::<Microphone>().stop();
    app.state::<Services>().speech.stop();
}

#[tauri::command]
fn hide_main(app: AppHandle) {
    stop_voice(app.clone());
    if let Some(window) = app.get_webview_window("main") {
        if app.state::<TrayAvailable>().0 {
            let _ = window.hide();
        } else {
            let _ = window.minimize();
        }
    }
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit("focus-composer", ());
    }
}

fn stop_all(app: &AppHandle) {
    if let Some(services) = app.try_state::<Services>() {
        services.generation.stop();
        stop_voice(app.clone());
        let _ = app.emit("work-stopped", ());
    }
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Xenode Ease", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Stop", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Xenode Ease", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &stop, &quit])?;
    let mut tray = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Xenode Ease")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show_main(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "stop" => stop_all(app),
            "quit" => {
                stop_all(app);
                app.exit(0);
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn run() -> Result<(), tauri::Error> {
    let open = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyF);
    let stop = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyX);
    let talk = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main(app)
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    let pressed = event.state() == ShortcutState::Pressed;
                    if shortcut == &talk {
                        if pressed {
                            show_main(app);
                        }
                        let _ = app.emit_to("main", "talk-shortcut", pressed);
                    } else if pressed {
                        if shortcut == &stop {
                            stop_all(app);
                        } else if shortcut == &open {
                            show_main(app);
                        }
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let directory = match std::env::var_os("XENODE_EASE_DESKTOP_DATA_DIR")
                .filter(|path| !path.is_empty())
            {
                Some(path) => PathBuf::from(path),
                None => app.path().app_local_data_dir()?,
            };
            let config = app.path().app_config_dir()?;
            let legacy_directory = std::env::var_os("XENODE_EASE_DATA_DIR")
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .or_else(|| {
                    app.path()
                        .home_dir()
                        .ok()
                        .map(|path| path.join(".xenode-ease"))
                });
            let legacy_usage = legacy_directory
                .as_ref()
                .map(|path| path.join("desk-settings.json"));
            app.manage(Services::new(&directory, &config, legacy_usage)?);
            app.manage(Microphone::default());
            let tray_available = tray(app.handle()).is_ok();
            let _ = app.global_shortcut().register(open);
            let _ = app.global_shortcut().register(stop);
            let _ = app.global_shortcut().register(talk);
            app.manage(TrayAvailable(tray_available));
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
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                stop_all(window.app_handle());
                if window.state::<TrayAvailable>().0 {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            preview_commands,
            list_notes,
            change_notes,
            list_tasks,
            task_detail,
            plan_status,
            plan_action,
            local_usage,
            model_status,
            save_provider_key,
            ask_model,
            stop_model,
            voice_status,
            start_voice,
            finish_voice,
            stop_voice,
            hide_main
        ])
        .run(tauri::generate_context!())
}

struct TrayAvailable(bool);
