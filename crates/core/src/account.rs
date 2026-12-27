//! Client for the established device, account and checkout endpoints.
use std::{net::IpAddr, time::Duration};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, Method, Url};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use ts_rs::TS;
use url::Host;

use crate::{AppError, ErrorCode};

const ACCOUNT_TIMEOUT: Duration = Duration::from_secs(12);
const MAX_RESPONSE: usize = 1024 * 1024;

#[derive(Debug, Default, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub speech_seconds: f64,
    pub ai_requests: u32,
    pub credits: f64,
}

#[derive(Debug, Default, Deserialize, Serialize, TS)]
pub struct UsagePeriods {
    pub today: Usage,
    pub month: Usage,
}

#[derive(Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CreditGrant {
    pub source: String,
    pub credits: f64,
    pub left: f64,
    pub expires_at: Option<String>,
}

#[derive(Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub slug: String,
    pub name: String,
    pub credits: u32,
    pub price_paise: u32,
}

#[derive(Deserialize, Serialize, TS)]
pub struct ActivePlan {
    pub name: String,
    pub status: Option<String>,
    pub until: Option<String>,
    pub ends: bool,
}

#[derive(Deserialize, Serialize, TS)]
pub struct Account {
    pub name: String,
    pub email: String,
    pub unlimited: bool,
    pub left: f64,
    pub grants: Vec<CreditGrant>,
    pub plan: Option<ActivePlan>,
    pub usage: UsagePeriods,
    pub plans: Vec<Offer>,
    pub packs: Vec<Offer>,
}

#[derive(Deserialize, TS)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PlanAction {
    Connect,
    ReopenLink,
    CheckLink,
    CancelLink,
    Redeem { code: String },
    Subscribe { plan: String },
    TopUp { pack: String },
    Cancel,
    Disconnect,
}

#[derive(Serialize, TS)]
pub struct PlanStatus {
    pub available: bool,
    pub account: Option<Account>,
    pub link_code: Option<String>,
    pub notice: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LinkReply {
    url: String,
    code: String,
}

#[derive(Deserialize)]
struct CheckoutReply {
    url: String,
}

pub struct DeviceLink {
    pub code: String,
    pub url: Url,
    pub secret: String,
    pub started: std::time::Instant,
}

#[derive(Clone)]
pub struct Office {
    client: Client,
    base: Url,
}

pub fn fingerprint(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

fn allowed_url(url: &Url) -> bool {
    let local = url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_matches(['[', ']'])
                .parse::<IpAddr>()
                .is_ok_and(|ip| ip.is_loopback() || matches!(ip, IpAddr::V4(v4) if v4.is_private()))
    });
    url.has_host()
        && url.port() != Some(0)
        && url.username().is_empty()
        && url.password().is_none()
        && (url.scheme() == "https" || url.scheme() == "http" && local)
}

pub fn web_url(raw: &str) -> Result<Url, AppError> {
    Url::parse(raw)
        .ok()
        .filter(allowed_url)
        .ok_or_else(|| AppError::new(ErrorCode::InvalidInput, "Enter a valid HTTPS address."))
}

pub fn base_url(raw: &str) -> Result<Url, AppError> {
    let mut url = web_url(raw.trim().trim_end_matches('/'))?;
    if url.query().is_some() || url.fragment().is_some() {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "The service address cannot contain a query or fragment.",
        ));
    }
    if url.scheme() == "http" && url.host_str() == Some("localhost") {
        url.set_host(Some("127.0.0.1")).map_err(|_| unavailable())?;
    }
    Ok(url)
}

pub fn endpoint(base: &Url, path: &str) -> Url {
    let mut url = base.clone();
    url.set_path(&format!(
        "{}/{}",
        base.path().trim_end_matches('/'),
        path.trim_start_matches('/')
    ));
    url
}

pub fn loopback_url(raw: &str) -> Result<Url, AppError> {
    let literal_loopback = Url::parse(raw.trim()).is_ok_and(|url| match url.host() {
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        _ => false,
    });
    if !literal_loopback {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "The local service must use 127.0.0.1 or ::1.",
        ));
    }
    base_url(raw)
}

pub fn http_client() -> Result<Client, AppError> {
    // Ring builds with the platform C toolchain on all supported desktop targets.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .user_agent(concat!("XenodeEase/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| unavailable())
}

fn unavailable() -> AppError {
    AppError::new(
        ErrorCode::Unavailable,
        "The Xenode Ease account service could not be reached. Try again shortly.",
    )
}

pub async fn read_json<T: DeserializeOwned>(
    mut response: reqwest::Response,
) -> Result<T, AppError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE {
            return Err(unavailable());
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| unavailable())
}

pub async fn service_error(response: reqwest::Response) -> AppError {
    let status = response.status().as_u16();
    let body = read_json::<Value>(response).await.ok();
    let code = body.as_ref().and_then(|value| value["code"].as_str());
    if status == 401 && code == Some("not_connected") {
        return AppError::new(
            ErrorCode::NotConnected,
            "This device is not connected to your Xenode Ease account.",
        );
    }
    if status == 402 {
        return AppError::new(ErrorCode::Credits, "Your Xenode Ease credits are used up.");
    }
    if status == 429 {
        return AppError::new(
            ErrorCode::Unavailable,
            "Too many requests. Try again in a moment.",
        );
    }
    if (400..500).contains(&status)
        && let Some(message) = body.as_ref().and_then(|value| value["error"].as_str())
    {
        return AppError::new(
            ErrorCode::InvalidInput,
            message.chars().take(300).collect::<String>(),
        );
    }
    unavailable()
}

impl Office {
    pub fn new(client: Client, base: Url) -> Self {
        Self { client, base }
    }

    async fn request<T: DeserializeOwned>(
        &self,
        route: &str,
        method: Method,
        secret: Option<&str>,
        body: Option<Value>,
    ) -> Result<T, AppError> {
        let url = endpoint(&self.base, &format!("api/freefall/{route}"));
        let mut request = self
            .client
            .request(method, url)
            .timeout(ACCOUNT_TIMEOUT)
            .header("Accept", "application/json");
        if let Some(secret) = secret {
            request = request.bearer_auth(secret);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let result = request.send().await.map_err(|_| unavailable())?;
        if !result.status().is_success() {
            return Err(service_error(result).await);
        }
        read_json(result).await
    }

    pub async fn link(&self, machine_id: &str, device_name: &str) -> Result<DeviceLink, AppError> {
        let mut entropy = [0; 32];
        getrandom::fill(&mut entropy).map_err(|_| {
            AppError::new(
                ErrorCode::Internal,
                "A new device key could not be created.",
            )
        })?;
        let secret = format!("ffk_{}", URL_SAFE_NO_PAD.encode(entropy));
        let label: String = device_name
            .trim()
            .chars()
            .filter(|ch| !ch.is_control())
            .take(60)
            .collect();
        let reply: LinkReply = self
            .request(
                "link",
                Method::POST,
                None,
                Some(json!({
                    "keyHash": fingerprint(&secret),
                    "pcHash": fingerprint(&format!("freefall {machine_id}")),
                    "name": if label.is_empty() { "My computer" } else { &label },
                })),
            )
            .await?;
        Ok(DeviceLink {
            code: reply.code,
            url: web_url(&reply.url)?,
            secret,
            started: std::time::Instant::now(),
        })
    }

    pub async fn account(&self, secret: &str) -> Result<Account, AppError> {
        self.request("account", Method::GET, Some(secret), None)
            .await
    }

    pub async fn disconnect(&self, secret: &str) -> Result<(), AppError> {
        let _: Value = self
            .request("account", Method::DELETE, Some(secret), None)
            .await?;
        Ok(())
    }

    pub async fn redeem(&self, secret: &str, code: &str) -> Result<(), AppError> {
        let code = code.trim();
        if code.is_empty() || code.chars().count() > 60 {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "Enter a promo code up to 60 characters.",
            ));
        }
        let _: Value = self
            .request(
                "redeem",
                Method::POST,
                Some(secret),
                Some(json!({ "code": code })),
            )
            .await?;
        Ok(())
    }

    pub async fn checkout(
        &self,
        secret: &str,
        subscription: bool,
        slug: &str,
    ) -> Result<Url, AppError> {
        let (route, body) = if subscription {
            ("subscribe", json!({ "plan": slug }))
        } else {
            ("topup", json!({ "pack": slug }))
        };
        let reply: CheckoutReply = self
            .request(route, Method::POST, Some(secret), Some(body))
            .await?;
        web_url(&reply.url)
    }

    pub async fn cancel(&self, secret: &str) -> Result<(), AppError> {
        let _: Value = self
            .request("cancel", Method::POST, Some(secret), Some(json!({})))
            .await?;
        Ok(())
    }
}
