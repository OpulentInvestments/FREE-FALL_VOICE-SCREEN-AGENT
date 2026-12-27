use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use keyring::Entry;
use serde::Deserialize;
use tokio::sync::{Mutex as AsyncMutex, oneshot};
use xenode_desktop_core::{
    AppError, ErrorCode,
    account::{
        DeviceLink, Office, PlanAction, PlanStatus, UsagePeriods, base_url, http_client,
        loopback_url,
    },
    generation::{self, DEEPSEEK, FIREWORKS, ModelAnswer, ModelProvider, ModelStatus},
    usage::UsageStore,
    voice::{self, SARVAM, VoiceProvider, VoiceStatus},
};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKey {
    Fireworks,
    Deepseek,
    Sarvam,
}

impl ProviderKey {
    fn profile(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Fireworks => ("fireworks", FIREWORKS, "FIREWORKS_API_KEY"),
            Self::Deepseek => ("deepseek", DEEPSEEK, "DEEPSEEK_API_KEY"),
            Self::Sarvam => ("sarvam", SARVAM, "SARVAM_API_KEY"),
        }
    }

    fn key(self) -> Result<Option<String>, AppError> {
        let (provider, base, env) = self.profile();
        if let Some(secret) = std::env::var(env).ok().filter(|key| !key.trim().is_empty()) {
            return Ok(Some(secret.trim().to_owned()));
        }
        read_key(provider, base)
    }

    pub fn save(self, secret: Option<&str>) -> Result<(), AppError> {
        let (provider, base, _) = self.profile();
        let entry = entry(provider, base)?;
        if let Some(secret) = secret {
            let secret = secret.trim();
            if secret.is_empty()
                || secret.len() > 2048
                || !secret.bytes().all(|byte| (33..=126).contains(&byte))
            {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    "Enter a valid provider API key.",
                ));
            }
            entry
                .set_secret(secret.as_bytes())
                .map_err(|_| vault_error())?;
        } else {
            remove_key(&entry)?;
        }
        Ok(())
    }
}

fn vault_error() -> AppError {
    AppError::new(
        ErrorCode::Storage,
        "The system credential store is unavailable. Unlock it and try again.",
    )
}

fn entry(provider: &str, base: &str) -> Result<Entry, AppError> {
    #[cfg(target_os = "windows")]
    let entry = Entry::new_with_target(
        &format!("FreefallLocal/cloud/{provider}/{base}"),
        "Xenode Ease",
        provider,
    );
    #[cfg(not(target_os = "windows"))]
    let entry = Entry::new("com.xenodelabs.ease.desktop", &format!("{provider}/{base}"));
    entry.map_err(|_| vault_error())
}

fn read_key(provider: &str, base: &str) -> Result<Option<String>, AppError> {
    match entry(provider, base)?.get_secret() {
        Ok(value) => String::from_utf8(value)
            .map(Some)
            .map_err(|_| vault_error()),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(vault_error()),
    }
}

fn remove_key(entry: &Entry) -> Result<(), AppError> {
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(vault_error()),
    }
}

fn setting(config: &Path, name: &str, legacy: &str, packaged: Option<&str>) -> Option<String> {
    for key in [name, legacy] {
        if let Ok(value) = std::env::var(key) {
            return Some(value.trim().to_owned());
        }
    }
    let file = config.join("xenode-ease.env");
    if let Ok(data) = std::fs::read_to_string(file) {
        for line in data.trim_start_matches('\u{feff}').lines().map(str::trim) {
            let line = line.strip_prefix("export ").unwrap_or(line);
            if let Some((key, value)) = line.split_once(['=', ':'])
                && [name, legacy].contains(&key.trim())
            {
                let value = value.split(" #").next().unwrap_or_default();
                return Some(value.trim().trim_matches(['"', '\'']).to_owned());
            }
        }
    }
    packaged.map(str::to_owned)
}

fn machine_id(hostname: &str) -> String {
    #[cfg(target_os = "windows")]
    let id = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            r"SOFTWARE\Microsoft\Cryptography",
            winreg::enums::KEY_READ | winreg::enums::KEY_WOW64_64KEY,
        )
        .and_then(|key| key.get_value::<String, _>("MachineGuid"))
        .ok();
    #[cfg(target_os = "linux")]
    let id = std::fs::read_to_string("/etc/machine-id").ok();
    #[cfg(target_os = "macos")]
    let id = std::process::Command::new("/usr/sbin/ioreg")
        .args(["-rd1", "-c", "IOPlatformExpertDevice"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .find_map(|line| {
                    let (_, id) = line.split_once(r#""IOPlatformUUID" ="#)?;
                    Some(id.trim().trim_matches('"').to_owned())
                })
        });
    id.as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .unwrap_or(hostname)
        .to_owned()
}

fn browser(url: &url::Url) -> Result<(), AppError> {
    open::that_detached(url.as_str())
        .map_err(|_| AppError::new(ErrorCode::Unavailable, "The browser could not be opened."))
}

fn not_connected() -> AppError {
    AppError::new(
        ErrorCode::NotConnected,
        "Connect this device to your account in Plan.",
    )
}

fn missing_key() -> AppError {
    AppError::new(
        ErrorCode::InvalidInput,
        "Save an API key for this provider in Settings.",
    )
}

#[derive(Default)]
pub struct Operation(Mutex<Option<Option<oneshot::Sender<()>>>>);

struct ActiveOperation<'a>(&'a Operation);

impl Drop for ActiveOperation<'_> {
    fn drop(&mut self) {
        let operation = self.0;
        *operation.0.lock().expect("operation lock poisoned") = None;
    }
}

impl Operation {
    pub fn stop(&self) {
        if let Some(sender) = self
            .0
            .lock()
            .expect("operation lock poisoned")
            .as_mut()
            .and_then(Option::take)
        {
            let _ = sender.send(());
        }
    }

    pub async fn run<T>(
        &self,
        work: impl Future<Output = Result<T, AppError>>,
    ) -> Result<T, AppError> {
        let (sender, receiver) = oneshot::channel();
        {
            let mut running = self.0.lock().expect("operation lock poisoned");
            if running.is_some() {
                return Err(AppError::new(
                    ErrorCode::Busy,
                    "An operation is already in progress.",
                ));
            }
            *running = Some(Some(sender));
        }
        let _running = ActiveOperation(self);
        tokio::select! {
            biased;
            _ = receiver => Err(AppError::new(ErrorCode::Cancelled, "Stopped.")),
            result = work => result,
        }
    }
}

pub struct Services {
    client: reqwest::Client,
    office: Option<Office>,
    gate: Option<url::Url>,
    local_speech: Option<url::Url>,
    local_model: Option<(url::Url, String)>,
    pending: AsyncMutex<Option<DeviceLink>>,
    usage: UsageStore,
    legacy_usage: Option<PathBuf>,
    pub generation: Operation,
    pub speech: Operation,
}

impl Services {
    pub fn new(
        data: &Path,
        config: &Path,
        legacy_usage: Option<PathBuf>,
    ) -> Result<Self, AppError> {
        let client = http_client()?;
        let office = setting(
            config,
            "XENODE_EASE_OFFICE",
            "FREEFALL_OFFICE",
            option_env!("XENODE_EASE_OFFICE"),
        )
        .and_then(|value| base_url(&value).ok())
        .map(|url| Office::new(client.clone(), url));
        let gate = setting(
            config,
            "XENODE_EASE_GATE",
            "FREEFALL_GATE",
            option_env!("XENODE_EASE_GATE"),
        )
        .and_then(|value| base_url(&value).ok());
        let local_speech = setting(
            config,
            "XENODE_EASE_WHISPER_LOCAL_BASE_URL",
            "FREEFALL_WHISPER_LOCAL_BASE_URL",
            None,
        )
        .map_or_else(
            || loopback_url("http://127.0.0.1:8178/v1"),
            |value| loopback_url(&value),
        )
        .ok();
        let local_model = setting(
            config,
            "XENODE_EASE_LOCAL_MODEL",
            "FREEFALL_LOCAL_MODEL",
            None,
        )
        .filter(|model| !model.is_empty())
        .and_then(|model| {
            let base = setting(
                config,
                "XENODE_EASE_LOCAL_MODEL_BASE_URL",
                "XENODE_EASE_OLLAMA_BASE_URL",
                None,
            )
            .unwrap_or_else(|| "http://127.0.0.1:11434/v1".to_owned());
            loopback_url(&base).ok().map(|url| (url, model))
        });
        std::fs::create_dir_all(data).map_err(|_| {
            AppError::new(
                ErrorCode::Storage,
                "The Xenode Ease data folder could not be created.",
            )
        })?;
        Ok(Self {
            client,
            office,
            gate,
            local_speech,
            local_model,
            pending: AsyncMutex::new(None),
            usage: UsageStore(data.join("usage.sqlite")),
            legacy_usage,
            generation: Operation::default(),
            speech: Operation::default(),
        })
    }

    fn gate_target(&self) -> Option<&str> {
        self.gate
            .as_ref()
            .map(|url| url.as_str().trim_end_matches('/'))
    }

    fn plan_key(&self) -> Result<Option<String>, AppError> {
        match self.gate_target() {
            Some(base) if self.office.is_some() => read_key("freefall", base),
            _ => Ok(None),
        }
    }

    pub fn model_status(&self) -> ModelStatus {
        ModelStatus {
            plan: self.plan_key().ok().flatten().is_some(),
            fireworks: ProviderKey::Fireworks.key().ok().flatten().is_some(),
            deepseek: ProviderKey::Deepseek.key().ok().flatten().is_some(),
            local: self.local_model.is_some(),
        }
    }

    pub fn voice_status(&self) -> VoiceStatus {
        VoiceStatus {
            plan: self.plan_key().ok().flatten().is_some(),
            sarvam: ProviderKey::Sarvam.key().ok().flatten().is_some(),
            local: self.local_speech.is_some(),
        }
    }

    pub async fn usage(&self) -> Result<UsagePeriods, AppError> {
        let usage = self.usage.clone();
        let legacy = self.legacy_usage.clone();
        crate::desktop::off_thread(move || {
            if let Some(path) = legacy {
                usage.import_legacy(&path)?;
            }
            usage.periods()
        })
        .await
    }

    pub async fn plan(&self, action: Option<PlanAction>) -> Result<PlanStatus, AppError> {
        let (Some(office), Some(gate)) = (&self.office, self.gate_target()) else {
            return Ok(PlanStatus {
                available: false,
                account: None,
                link_code: None,
                notice: None,
            });
        };
        let mut pending = self.pending.lock().await;
        if pending
            .as_ref()
            .is_some_and(|link| link.started.elapsed() >= Duration::from_secs(15 * 60))
        {
            *pending = None;
        }
        let gate = gate.to_owned();
        let saved = crate::desktop::off_thread({
            let gate = gate.clone();
            move || read_key("freefall", &gate)
        })
        .await?;

        let mut overview = PlanStatus {
            available: true,
            link_code: pending.as_ref().map(|link| link.code.clone()),
            account: None,
            notice: None,
        };

        match action {
            Some(PlanAction::Connect) => {
                if let Some(key) = saved.as_deref() {
                    match office.account(key).await {
                        Ok(account) => {
                            overview.account = Some(account);
                            return Ok(overview);
                        }
                        Err(error) if error.code == ErrorCode::NotConnected => {}
                        Err(error) => return Err(error),
                    }
                }
                if pending.is_none() {
                    let hostname = gethostname::gethostname().to_string_lossy().into_owned();
                    let machine = machine_id(&hostname);
                    *pending = Some(office.link(&machine, &hostname).await?);
                }
                if let Some(link) = pending.as_ref() {
                    overview.link_code = Some(link.code.clone());
                    if let Err(error) = browser(&link.url) {
                        overview.notice = Some(error.message);
                    }
                }
            }
            Some(PlanAction::ReopenLink) => {
                if let Some(link) = pending.as_ref() {
                    browser(&link.url)?;
                } else {
                    overview.notice = Some(
                        "The connection code expired. Start again to get a new code.".to_owned(),
                    );
                }
            }
            Some(PlanAction::CheckLink) => {
                let Some(link) = pending.as_ref() else {
                    overview.notice = Some(
                        "The connection code expired. Start again to get a new code.".to_owned(),
                    );
                    return Ok(overview);
                };
                match office.account(&link.secret).await {
                    Ok(account) => {
                        let secret = link.secret.clone();
                        crate::desktop::off_thread(move || {
                            entry("freefall", &gate)?
                                .set_secret(secret.as_bytes())
                                .map_err(|_| vault_error())
                        })
                        .await?;
                        *pending = None;
                        overview.link_code = None;
                        overview.account = Some(account);
                        overview.notice = Some("Device connected.".to_owned());
                    }
                    Err(error) if error.code == ErrorCode::NotConnected => {
                        overview.notice = Some("Waiting for approval in your browser.".to_owned());
                    }
                    Err(error) => return Err(error),
                }
            }
            Some(PlanAction::CancelLink) => {
                *pending = None;
                overview.link_code = None;
            }
            Some(PlanAction::Disconnect) => {
                if let Some(key) = saved {
                    match office.disconnect(&key).await {
                        Err(error) if error.code != ErrorCode::NotConnected => return Err(error),
                        _ => {}
                    }
                    crate::desktop::off_thread(move || remove_key(&entry("freefall", &gate)?))
                        .await?;
                }
                *pending = None;
                overview.link_code = None;
                overview.notice = Some("Device disconnected.".to_owned());
            }
            Some(PlanAction::Subscribe { ref plan })
            | Some(PlanAction::TopUp { pack: ref plan }) => {
                let key = saved.as_deref().ok_or_else(not_connected)?;
                // The server decides the price and allowed offers. It supplies the browser URL.
                overview.account = Some(office.account(key).await?);
                let url = office
                    .checkout(
                        key,
                        matches!(action, Some(PlanAction::Subscribe { .. })),
                        plan,
                    )
                    .await?;
                browser(&url)?;
                overview.notice = Some(
                    "Checkout opened in your browser. Refresh the balance after payment."
                        .to_owned(),
                );
            }
            Some(PlanAction::Redeem { code }) => {
                let key = saved.as_deref().ok_or_else(not_connected)?;
                office.redeem(key, &code).await?;
                self.refresh_after_change(office, key, &mut overview, "Promo code redeemed.")
                    .await;
            }
            Some(PlanAction::Cancel) => {
                let key = saved.as_deref().ok_or_else(not_connected)?;
                office.cancel(key).await?;
                self.refresh_after_change(
                    office,
                    key,
                    &mut overview,
                    "Cancellation scheduled for the end of the current period.",
                )
                .await;
            }
            None => {
                if let Some(key) = saved {
                    match office.account(&key).await {
                        Ok(account) => overview.account = Some(account),
                        Err(error) if error.code == ErrorCode::NotConnected => {
                            overview.notice = Some(error.message)
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
        }
        Ok(overview)
    }

    async fn refresh_after_change(
        &self,
        office: &Office,
        key: &str,
        status: &mut PlanStatus,
        success: &str,
    ) {
        match office.account(key).await {
            Ok(account) => {
                status.account = Some(account);
                status.notice = Some(success.to_owned());
            }
            Err(_) => {
                status.notice = Some(format!("{success} Refresh to see the updated account."))
            }
        }
    }

    pub async fn ask(
        &self,
        provider: ModelProvider,
        text: &str,
        progress: impl FnMut(&str),
    ) -> Result<ModelAnswer, AppError> {
        self.generation
            .run(async {
                let target = match provider {
                    ModelProvider::Plan => {
                        let base = self.gate.clone().ok_or_else(not_connected)?;
                        let target = self.gate_target().ok_or_else(not_connected)?.to_owned();
                        let secret =
                            crate::desktop::off_thread(move || read_key("freefall", &target))
                                .await?
                                .ok_or_else(not_connected)?;
                        Some((base, secret))
                    }
                    ModelProvider::Fireworks => Some(Self::direct(ProviderKey::Fireworks).await?),
                    ModelProvider::Deepseek => Some(Self::direct(ProviderKey::Deepseek).await?),
                    ModelProvider::Local => None,
                };
                let answer = if let Some((base, secret)) = target {
                    generation::ask_with_progress(
                        &self.client,
                        &base,
                        provider,
                        &secret,
                        text,
                        progress,
                    )
                    .await?
                } else {
                    let (base, model) = self.local_model.as_ref().ok_or_else(|| {
                        AppError::new(
                            ErrorCode::InvalidInput,
                            "Configure a loopback model server and a model name.",
                        )
                    })?;
                    generation::ask_local(base, model, text, progress).await?
                };
                let credits = answer.tokens.estimated_credits(provider);
                let usage = self.usage.clone();
                let _ = crate::desktop::off_thread(move || usage.record(0.0, 1, credits)).await;
                Ok(answer)
            })
            .await
    }

    async fn direct(provider: ProviderKey) -> Result<(url::Url, String), AppError> {
        let base = base_url(provider.profile().1)?;
        let key = crate::desktop::off_thread(move || provider.key())
            .await?
            .ok_or_else(missing_key)?;
        Ok((base, key))
    }

    pub async fn check_voice(&self, provider: VoiceProvider) -> Result<(), AppError> {
        self.speech_credentials(provider).await.map(|_| ())
    }

    async fn speech_credentials(
        &self,
        provider: VoiceProvider,
    ) -> Result<(url::Url, Option<String>), AppError> {
        match provider {
            VoiceProvider::Plan => {
                let base = self.gate.clone().ok_or_else(not_connected)?;
                let target = self.gate_target().ok_or_else(not_connected)?.to_owned();
                let key = crate::desktop::off_thread(move || read_key("freefall", &target))
                    .await?
                    .ok_or_else(not_connected)?;
                Ok((base, Some(key)))
            }
            VoiceProvider::Sarvam => Self::direct(ProviderKey::Sarvam)
                .await
                .map(|(base, key)| (base, Some(key))),
            VoiceProvider::Local => self
                .local_speech
                .clone()
                .map(|base| (base, None))
                .ok_or_else(|| {
                    AppError::new(
                        ErrorCode::InvalidInput,
                        "Set a valid loopback address for the local Whisper server.",
                    )
                }),
        }
    }

    pub async fn transcribe(
        &self,
        provider: VoiceProvider,
        language: &str,
        samples: &[i16],
    ) -> Result<String, AppError> {
        let (base, key) = self.speech_credentials(provider).await?;
        let text = match key {
            Some(key) => voice::transcribe(&base, provider, &key, language, samples).await?,
            None => voice::transcribe_local(&base, language, samples).await?,
        };
        let count = samples.len();
        let usage = self.usage.clone();
        let _ = crate::desktop::off_thread(move || {
            usage.record(
                count as f64 / f64::from(voice::SAMPLE_RATE),
                0,
                if matches!(provider, VoiceProvider::Local) {
                    0.0
                } else {
                    voice::speech_credits(count)
                },
            )
        })
        .await;
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{AppError, ErrorCode, Operation};
    use std::{future, pin::pin};

    #[tokio::test]
    async fn stop_cancels_in_flight_work_and_releases_the_next_request() {
        let operation = Operation::default();
        let mut running = pin!(operation.run(future::pending::<Result<(), AppError>>()));
        tokio::select! {
            biased;
            _ = &mut running => panic!("a pending operation ended before it was stopped"),
            _ = future::ready(()) => {}
        }
        assert_eq!(
            operation.run(async { Ok(()) }).await.unwrap_err().code,
            ErrorCode::Busy
        );
        operation.stop();
        assert_eq!(running.await.unwrap_err().code, ErrorCode::Cancelled);
        assert_eq!(operation.run(async { Ok(42) }).await.unwrap(), 42);
    }
}
