//! Task runner invoking the verified `freefall-windows` native Rust binary.
//! Enforces interactive consent before Drive mode and supports instant Emergency Stop.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::error::AppError;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRequest {
    pub prompt: String,
    pub mode: String,
    pub private_app: Option<String>,
    pub use_fake_screen: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskLogEvent {
    pub stream: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskFinishedEvent {
    pub ok: bool,
    pub exit_code: i32,
}

pub struct TaskRunner {
    active: Arc<Mutex<Option<Child>>>,
    drive_consent_accepted: bool,
}

impl TaskRunner {
    pub fn new() -> Self {
        Self {
            active: Arc::new(Mutex::new(None)),
            drive_consent_accepted: false,
        }
    }

    pub fn is_drive_consent_accepted(&self) -> bool {
        self.drive_consent_accepted
    }

    pub fn set_drive_consent(&mut self, accepted: bool) {
        self.drive_consent_accepted = accepted;
    }

    pub fn emergency_stop(&self) -> bool {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
                return true;
            }
        }
        false
    }

    pub fn launch(
        &self,
        app: AppHandle,
        port: u16,
        owner_token: Option<&str>,
        req: TaskRequest,
    ) -> Result<(), AppError> {
        let prompt = req.prompt.trim().to_string();
        if prompt.is_empty() || prompt.len() > 2000 {
            return Err(AppError::Runner("La requête est vide ou trop longue.".into()));
        }

        let mode = match req.mode.as_str() {
            "dry-run" | "guide" | "background" | "drive" => req.mode.as_str(),
            _ => return Err(AppError::Runner("Mode d'exécution non reconnu.".into())),
        };

        if mode == "drive" && !self.drive_consent_accepted {
            return Err(AppError::ConsentRequired);
        }

        // Stop any previous active task before launching a new one.
        let _ = self.emergency_stop();

        let client_exe = resolve_client_executable()?;
        let mut cmd = Command::new(&client_exe);
        cmd.args([
            "--brain",
            &format!("ws://127.0.0.1:{port}/v1/session"),
            "--mode",
            mode,
            "--text",
            &prompt,
        ]);

        if req.use_fake_screen {
            cmd.arg("--fake");
        }
        if let Some(app_name) = req.private_app.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            cmd.args(["--private", app_name]);
        }
        if let Some(token) = owner_token {
            cmd.env("FREEFALL_OWNER_TOKEN", token);
        }

        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|_| {
            AppError::Runner("binaire freefall-windows introuvable (exécutez cargo build)".into())
        })?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        if let Ok(mut guard) = self.active.lock() {
            *guard = Some(child);
        }

        if let Some(out) = stdout {
            let app_out = app.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    let _ = app_out.emit(
                        "task-log",
                        TaskLogEvent {
                            stream: "stdout".into(),
                            line,
                        },
                    );
                }
            });
        }

        if let Some(err) = stderr {
            let app_err = app.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    let _ = app_err.emit(
                        "task-log",
                        TaskLogEvent {
                            stream: "stderr".into(),
                            line,
                        },
                    );
                }
            });
        }

        let active_ref = Arc::clone(&self.active);
        std::thread::spawn(move || {
            let exit_code = loop {
                std::thread::sleep(Duration::from_millis(80));
                let status = if let Ok(mut guard) = active_ref.lock() {
                    if let Some(child) = guard.as_mut() {
                        match child.try_wait() {
                            Ok(Some(s)) => {
                                *guard = None;
                                Some(s.code().unwrap_or(1))
                            }
                            Ok(None) => None,
                            Err(_) => {
                                *guard = None;
                                Some(1)
                            }
                        }
                    } else {
                        Some(0)
                    }
                } else {
                    Some(1)
                };
                if let Some(code) = status {
                    break code;
                }
            };
            let _ = app.emit(
                "task-finished",
                TaskFinishedEvent {
                    ok: exit_code == 0,
                    exit_code,
                },
            );
        });

        Ok(())
    }
}

use std::time::Duration;

fn resolve_client_executable() -> Result<PathBuf, AppError> {
    if let Ok(cwd) = std::env::current_dir() {
        for candidate in [
            cwd.join("clients").join("target").join("release").join("freefall-windows.exe"),
            cwd.join("clients").join("target").join("debug").join("freefall-windows.exe"),
            cwd.join("..").join("clients").join("target").join("release").join("freefall-windows.exe"),
            cwd.join("..").join("clients").join("target").join("debug").join("freefall-windows.exe"),
            cwd.join("..").join("..").join("clients").join("target").join("release").join("freefall-windows.exe"),
            cwd.join("..").join("..").join("clients").join("target").join("debug").join("freefall-windows.exe"),
        ] {
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Ok(PathBuf::from("freefall-windows.exe"))
}
