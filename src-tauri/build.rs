fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest = tauri_build::AppManifest::new().commands(&[
            "preview_commands",
            "list_notes",
            "change_notes",
            "list_tasks",
            "task_detail",
        ]);
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    }
    Ok(())
}
