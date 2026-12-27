fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "preview_commands",
        "list_notes",
        "change_notes",
        "list_tasks",
        "task_detail",
        "plan_status",
        "plan_action",
        "local_usage",
        "model_status",
        "save_provider_key",
        "ask_model",
        "stop_model",
        "voice_status",
        "start_voice",
        "finish_voice",
        "stop_voice",
        "hide_main",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
